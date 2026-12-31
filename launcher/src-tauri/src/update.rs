//! Update check: asks GitHub for the newest TZ-VI Launcher release (Okaf6/TZ-VI-Launcher) and
//! compares its version tag with this launcher's own version; where the tag is not a version,
//! its launcher file with this one (by sha256). Only the release's public data is read;
//! nothing about this PC is sent. "Update now" downloads that release's installer, checks it
//! against the sha256 GitHub publishes for it, starts it and closes the launcher.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use serde::Serialize;
use sha2::{Digest, Sha256};

const RELEASES: &str = "https://api.github.com/repos/Okaf6/TZ-VI-Launcher/releases/latest";
const RELEASES_PAGE: &str = "https://github.com/Okaf6/TZ-VI-Launcher/releases";

#[derive(Serialize, Default)]
pub struct Update {
    /// The check reached GitHub.
    checked: bool,
    /// A newer launcher is out.
    available: bool,
    tag: String,
    name: String,
    published: String,
    url: String,
    notes: String,
    error: String,
    /// This launcher's version.
    current: String,
    /// The release's installer, for "Update now" (empty if the release has none).
    setup_url: String,
    setup_sha: String,
}

/// "v0.3.0", "0.3.0" or "launcher-v0.3.0" as (0, 3, 0); a suffix such as "-rc.1" is ignored.
fn version_of(tag: &str) -> Option<(u64, u64, u64)> {
    let start = tag.find(|c: char| c.is_ascii_digit())?;
    let core = tag[start..].split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    let major = parts.next()??;
    Some((major, parts.next().flatten().unwrap_or(0), parts.next().flatten().unwrap_or(0)))
}

/// Where a release's files may come from: this repository's own release downloads.
const DOWNLOADS: &str = "https://github.com/Okaf6/TZ-VI-Launcher/releases/download/";

fn own_sha_and_time() -> Option<(String, std::time::SystemTime)> {
    let exe = std::env::current_exe().ok()?;
    let bytes = std::fs::read(&exe).ok()?;
    let time = std::fs::metadata(&exe).and_then(|m| m.modified()).ok()?;
    Some((hex::encode(Sha256::digest(&bytes)), time))
}

/// "2026-12-03T04:58:11Z" as seconds since 1970, close enough to compare.
pub(crate) fn epoch_of(stamp: &str) -> Option<u64> {
    let (date, time) = stamp.trim_end_matches('Z').split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':').map(|p| p.parse::<f64>().ok());
    let (h, min, s) = (t.next()??, t.next()??, t.next()??);
    // Days from 1970 (civil-from-days, Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((days * 86_400) as u64 + (h * 3600.0 + min * 60.0 + s) as u64)
}

fn check() -> Update {
    let mut up = Update { url: RELEASES_PAGE.into(), current: env!("CARGO_PKG_VERSION").into(), ..Update::default() };
    let out = Command::new("curl.exe")
        .args(["-s", "-L", "--max-time", "8", "-H", "User-Agent: TZ-VI-Launcher", "-H", "Accept: application/vnd.github+json", RELEASES])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(crate::CREATE_NO_WINDOW)
        .output();
    let Ok(out) = out else {
        up.error = "curl.exe was not found".into();
        return up;
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        up.error = "GitHub did not answer".into();
        return up;
    };
    let Some(tag) = v.get("tag_name").and_then(|x| x.as_str()) else {
        let message = v.get("message").and_then(|x| x.as_str()).unwrap_or("");
        up.error = if message.is_empty() || message == "Not Found" { "No release on GitHub yet".to_owned() } else { message.to_owned() };
        return up;
    };
    up.checked = true;
    up.tag = tag.to_owned();
    up.name = v.get("name").and_then(|x| x.as_str()).unwrap_or(tag).to_owned();
    up.published = v.get("published_at").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    up.url = v.get("html_url").and_then(|x| x.as_str()).unwrap_or(RELEASES_PAGE).to_owned();
    up.notes = v.get("body").and_then(|x| x.as_str()).unwrap_or("").chars().take(600).collect();

    let assets: Vec<serde_json::Value> = v.get("assets").and_then(|a| a.as_array()).cloned().unwrap_or_default();
    let name_of = |a: &serde_json::Value| a.get("name").and_then(|x| x.as_str()).unwrap_or("").to_owned();
    let sha_of = |a: &serde_json::Value| {
        a.get("digest").and_then(|x| x.as_str()).map(|d| d.trim_start_matches("sha256:").to_ascii_lowercase()).unwrap_or_default()
    };
    // The installer, for "Update now": only from this repository's downloads, and only with
    // a sha256 to check it against.
    if let Some(setup) = assets.iter().find(|a| {
        let n = name_of(a).to_ascii_lowercase();
        n.contains("launcher") && n.contains("setup") && n.ends_with(".exe")
    }) {
        let url = setup.get("browser_download_url").and_then(|x| x.as_str()).unwrap_or("");
        let sha = sha_of(setup);
        if url.starts_with(DOWNLOADS) && sha.len() == 64 {
            up.setup_url = url.to_owned();
            up.setup_sha = sha;
        }
    }
    // A version tag decides: newer than this launcher's version is an update.
    if let (Some(theirs), Some(ours)) = (version_of(tag), version_of(env!("CARGO_PKG_VERSION"))) {
        up.available = theirs > ours;
        return up;
    }
    // Else the release's launcher, by its sha256 ("sha256:..." in the asset's digest).
    let digest = assets
        .iter()
        .find(|a| {
            let n = name_of(a);
            n.starts_with("TZ-VI") && n.contains("Launcher") && n.ends_with(".exe") && !n.to_ascii_lowercase().contains("setup")
        })
        .map(sha_of)
        .filter(|d| d.len() == 64);
    let Some(digest) = digest else { return up };
    let Some((own, built)) = own_sha_and_time() else { return up };
    if digest == own {
        return up;
    }
    // A different file: only an update if GitHub's is newer than this one.
    let built = built.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    up.available = epoch_of(&up.published).is_some_and(|p| p > built);
    up
}

#[tauri::command]
pub async fn check_update() -> Update {
    tauri::async_runtime::spawn_blocking(check).await.unwrap_or_default()
}

/// Downloads the newest release's installer, checks its sha256, starts it and closes the
/// launcher so the installer can replace it. The address and sum come from the check again
/// here, never from the page.
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    let setup = tauri::async_runtime::spawn_blocking(|| -> Result<std::path::PathBuf, String> {
        let up = check();
        if !up.available || up.setup_url.is_empty() {
            return Err("There is no newer launcher with an installer to download.".into());
        }
        let dir = crate::root().join("cache").join("launcher-update");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = up.setup_url.rsplit('/').next().unwrap_or("setup.exe").replace(['"', '\\', '/', ':'], "");
        let path = dir.join(if name.to_ascii_lowercase().ends_with(".exe") { name } else { "TZ-VI-Launcher-setup.exe".into() });
        let ok = Command::new("curl.exe")
            .args(["-s", "-L", "--fail", "--max-time", "600", "-H", "User-Agent: TZ-VI-Launcher", "-o"])
            .arg(&path)
            .arg(&up.setup_url)
            .stdin(Stdio::null())
            .creation_flags(crate::CREATE_NO_WINDOW)
            .status()
            .map_err(|e| e.to_string())?
            .success();
        if !ok {
            return Err("The download did not finish.".into());
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        if hex::encode(Sha256::digest(&bytes)) != up.setup_sha {
            let _ = std::fs::remove_file(&path);
            return Err("The downloaded installer does not match the sha256 GitHub lists for it, so it was deleted.".into());
        }
        Ok(path)
    })
    .await
    .map_err(|e| e.to_string())??;
    Command::new(&setup).spawn().map_err(|e| format!("could not start the installer: {e}"))?;
    app.exit(0);
    Ok(())
}

/// Sites the launcher may open in the browser: the builds' GitHub pages,
/// PortWatch, and where Rust and its build tools come from.
const OPEN_OK: &[&str] = &[
    "https://github.com/",
    "https://git.larpcity.xyz/",
    "https://portwatch-vi.xyz/",
    "https://rustup.rs/",
    "https://visualstudio.microsoft.com/",
    "https://codeberg.org/",
    "https://git.gtahub.st/",
    "https://gtahub.st/",
    "https://codefloe.com/",
    "https://gitlab.com/",
    "https://radicle.network/",
    "https://americasm.tech/",
];

/// Opens one of those pages in the browser. Other addresses are refused.
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !OPEN_OK.iter().any(|ok| url.starts_with(ok)) || url.contains(['"', ' ', '\n', '^', '&', '|']) {
        return Err("not a page the launcher opens".into());
    }
    Command::new("explorer").arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod version_tests {
    use super::version_of;

    #[test]
    fn versions() {
        assert_eq!(version_of("v0.3.0"), Some((0, 3, 0)));
        assert_eq!(version_of("launcher-v1.2"), Some((1, 2, 0)));
        assert_eq!(version_of("0.10.1-rc.2"), Some((0, 10, 1)));
        assert!(version_of("v0.10.0") > version_of("0.9.9"));
        assert_eq!(version_of("latest"), None);
    }
}
