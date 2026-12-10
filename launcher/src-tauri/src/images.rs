//! The pictures PortWatch shows for each build: an effort's own image on PortWatch
//! (`assets/img/...`), else the repository owner's avatar (GitHub, or `<host>/<owner>.png`
//! on Forgejo and Gitea hosts). The window never loads a remote picture itself (its CSP
//! allows none): it asks here by key, the launcher fetches the picture once, keeps it in
//! `cache\img`, and returns it as a `data:` URL.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use crate::net;

/// Pictures change rarely; a week is plenty.
const IMAGE_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
/// A picture that was missing is asked again after a day.
const MISSING_AGE: Duration = Duration::from_secs(24 * 3600);
const MAX_BYTES: usize = 3 * 1024 * 1024;
/// Hosts whose repositories PortWatch writes as `host/owner/name`.
const HOSTS: &[&str] = &["codeberg.org", "codefloe.com", "git.gtahub.st", "git.larpcity.xyz", "gitea.com"];

fn part_ok(p: &str) -> bool {
    !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// The URL for a key, or None when the key is not one of the known shapes.
fn url_of(key: &str) -> Option<String> {
    if let Some(rest) = key.strip_prefix("assets/img/") {
        let ok = !rest.contains("..") && rest.split('/').all(part_ok);
        return ok.then(|| format!("https://portwatch-vi.xyz/{key}"));
    }
    let parts: Vec<&str> = key.split('/').collect();
    match parts.as_slice() {
        // LarpCity's GitHub account is suspended; the picture is the forge's.
        [owner, name] if owner.eq_ignore_ascii_case("larpcity") && part_ok(name) => Some("https://git.larpcity.xyz/larpcity.png".into()),
        [owner, name] if part_ok(owner) && part_ok(name) => Some(format!("https://github.com/{owner}.png?size=256")),
        [host, owner, name] if HOSTS.contains(&host.to_ascii_lowercase().as_str()) && part_ok(owner) && part_ok(name) => {
            Some(format!("https://{}/{owner}.png", host.to_ascii_lowercase()))
        }
        _ => None,
    }
}

fn mime_of(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("image/png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF8") {
        Some("image/gif")
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub(crate) fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn file_of(key: &str) -> PathBuf {
    let name: String = key.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
    crate::root().join("cache").join("img").join(name)
}

fn age(path: &PathBuf) -> Option<Duration> {
    let m = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(SystemTime::now().duration_since(m).unwrap_or_default())
}

fn load(key: &str) -> Option<String> {
    let url = url_of(key)?;
    let path = file_of(key);
    let cached = std::fs::read(&path).ok();
    let fresh = match (&cached, age(&path)) {
        (Some(b), Some(a)) if b.is_empty() => a < MISSING_AGE,
        (Some(_), Some(a)) => a < IMAGE_AGE,
        _ => false,
    };
    let bytes = if fresh {
        cached.unwrap_or_default()
    } else {
        match net::get(&url, Some("image/*")) {
            Ok((200, b)) if b.len() <= MAX_BYTES && mime_of(&b).is_some() => {
                let _ = std::fs::create_dir_all(path.parent()?);
                let _ = std::fs::write(&path, &b);
                b
            }
            // A clear "not there": remember it, so it is not asked on every page.
            Ok(_) => {
                let _ = std::fs::create_dir_all(path.parent()?);
                let _ = std::fs::write(&path, []);
                Vec::new()
            }
            // No connection: use what is cached, however old.
            Err(_) => cached.unwrap_or_default(),
        }
    };
    let mime = mime_of(&bytes)?;
    Some(format!("data:{mime};base64,{}", base64(&bytes)))
}

/// A build's picture as a `data:` URL, or None when it has none.
#[tauri::command]
pub async fn build_image(key: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || load(&key)).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(url_of("iceboerg00/larp-amd").as_deref(), Some("https://github.com/iceboerg00.png?size=256"));
        assert_eq!(url_of("larpcity/larp").as_deref(), Some("https://git.larpcity.xyz/larpcity.png"));
        assert_eq!(url_of("larpcity/larpcity-neo").as_deref(), Some("https://git.larpcity.xyz/larpcity.png"));
        assert_eq!(url_of("assets/img/efforts/suri.jpg").as_deref(), Some("https://portwatch-vi.xyz/assets/img/efforts/suri.jpg"));
        assert_eq!(url_of("codeberg.org/a/b").as_deref(), Some("https://codeberg.org/a.png"));
        assert!(url_of("evil.com/a/b").is_none());
        assert!(url_of("assets/img/../x").is_none());
        assert!(url_of("a/b/c/d").is_none());
        assert_eq!(base64(b"hello"), "aGVsbG8=");
    }
}
