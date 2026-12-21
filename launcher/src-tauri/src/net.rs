//! Reading the web: PortWatch's public stats and GitHub's public release and
//! repository pages. LarpCity publishes on GitHub again. A name written as
//! `git.larpcity.xyz/larpcity/larp` is read as `larpcity/larp`. Everything goes through Windows' own
//! `curl.exe`, and every answer is kept in the launcher's cache folder, so a
//! page that is opened again asks nothing. Nothing about this PC is sent.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use crate::CREATE_NO_WINDOW;

pub const USER_AGENT: &str = "User-Agent: VI-Builds-Launcher";
const COMMUNITY: &str = "https://portwatch-vi.xyz/data/community.json";
const TRACKER: &str = "https://portwatch-vi.xyz/data/tracker.json";
/// PortWatch refreshes every 3 hours.
const PORTWATCH_AGE: Duration = Duration::from_secs(3 * 3600);
const GITHUB_AGE: Duration = Duration::from_secs(3600);

/// `curl.exe` from Windows itself, not one that happens to be first on PATH.
pub fn curl() -> Command {
    let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    let own = windows.join("System32").join("curl.exe");
    let mut cmd = Command::new(if own.exists() { own } else { PathBuf::from("curl.exe") });
    cmd.stdin(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// GET a page: (HTTP status, body). Status 0 means no answer at all.
pub fn get(url: &str, accept: Option<&str>) -> Result<(u16, Vec<u8>), String> {
    get_for(url, accept, 25)
}

fn get_for(url: &str, accept: Option<&str>, seconds: u64) -> Result<(u16, Vec<u8>), String> {
    let mut cmd = curl();
    let limit = seconds.to_string();
    cmd.args(["-s", "-L", "--max-time", &limit, "-H", USER_AGENT, "-w", "\n%{http_code}"]);
    if let Some(accept) = accept {
        cmd.args(["-H", &format!("Accept: {accept}")]);
    }
    let out = cmd.arg(url).stderr(Stdio::null()).output().map_err(|e| format!("curl.exe could not start: {e}"))?;
    let mut body = out.stdout;
    let nl = body.iter().rposition(|&b| b == b'\n').ok_or("no answer")?;
    let code: u16 = std::str::from_utf8(&body[nl + 1..]).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    body.truncate(nl);
    if code == 0 {
        return Err("no connection".into());
    }
    Ok((code, body))
}

fn cache_dir() -> PathBuf {
    crate::root().join("cache")
}

/// A cached answer: its value, how old it is, and why a fresh one failed (if it did).
struct Cached {
    value: Value,
    age: u64,
    error: Option<String>,
}

fn cached(name: &str, max_age: Duration, force: bool, fetch: impl FnOnce() -> Result<Value, String>) -> Cached {
    let path = cache_dir().join(name);
    let age = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok());
    let old = || std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
    if !force {
        if let (Some(age), Some(value)) = (age, old()) {
            if age < max_age {
                return Cached { value, age: age.as_secs(), error: None };
            }
        }
    }
    match fetch() {
        Ok(value) => {
            let _ = std::fs::create_dir_all(cache_dir());
            let _ = std::fs::write(&path, serde_json::to_vec(&value).unwrap_or_default());
            Cached { value, age: 0, error: None }
        }
        // Offline or refused: the last answer is better than none.
        Err(error) => Cached { value: old().unwrap_or(Value::Null), age: age.map(|a| a.as_secs()).unwrap_or(0), error: Some(error) },
    }
}

fn json_of(url: &str) -> Result<Value, String> {
    let (code, body) = get(url, None)?;
    if code != 200 {
        return Err(format!("{url} answered {code}"));
    }
    serde_json::from_slice(&body).map_err(|e| format!("{url}: {e}"))
}

fn portwatch(force: bool) -> Value {
    let community = cached("portwatch-community.json", PORTWATCH_AGE, force, || json_of(COMMUNITY));
    let tracker = cached("portwatch-tracker.json", PORTWATCH_AGE, force, || {
        // Only the parts the launcher shows: the whole file is over 400 KB.
        let full = json_of(TRACKER)?;
        Ok(json!({
            "efforts": full.get("efforts").cloned().unwrap_or(Value::Null),
            "nukedBuilds": full.get("nukedBuilds").cloned().unwrap_or(Value::Null),
            "flagged": full.get("flagged").cloned().unwrap_or(Value::Null),
            "updated": full.get("updated").cloned().unwrap_or(Value::Null),
        }))
    });
    json!({
        "community": community.value,
        "tracker": tracker.value,
        "age": community.age.max(tracker.age),
        "error": community.error.or(tracker.error),
    })
}

#[tauri::command]
pub async fn portwatch_data(force: Option<bool>) -> Value {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || portwatch(force)).await.unwrap_or(Value::Null)
}

/// `owner/name`, also when PortWatch writes `git.larpcity.xyz/owner/name` or a full page URL.
pub fn repo_name(repo: &str) -> String {
    let mut s = repo.trim().trim_end_matches('/');
    if let Some(rest) = s.strip_suffix(".git") {
        s = rest;
    }
    let s = s.trim_start_matches("https://").trim_start_matches("http://");
    let s = s.trim_start_matches("www.");
    let lower = s.to_ascii_lowercase();
    for host in ["git.larpcity.xyz/", "github.com/"] {
        if lower.starts_with(host) {
            return s[host.len()..].to_owned();
        }
    }
    s.to_owned()
}

/// "owner/name", in GitHub's own characters only.
pub fn valid_repo(repo: &str) -> bool {
    let repo = repo_name(repo);
    let mut parts = repo.split('/');
    let ok = |p: Option<&str>| {
        p.is_some_and(|p| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)))
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

/// A branch or tag name that is safe in a URL path.
pub fn valid_ref(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_./+".contains(c))
}

fn trim_release(r: &Value) -> Value {
    let assets: Vec<Value> = r
        .get("assets")
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .map(|x| {
                    json!({
                        "name": x.get("name"),
                        "size": x.get("size"),
                        "url": x.get("browser_download_url"),
                        "digest": x.get("digest"),
                        "downloads": x.get("download_count"),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let body: String = r.get("body").and_then(|b| b.as_str()).unwrap_or("").chars().take(3000).collect();
    json!({
        "tag": r.get("tag_name"),
        "name": r.get("name"),
        "published": r.get("published_at"),
        "prerelease": r.get("prerelease"),
        "url": r.get("html_url"),
        "body": body,
        "assets": assets,
    })
}

/// LarpCity's forge. Releases are on GitHub again (`larpcity/larp`, `larpcity/larpcity-neo`).
/// Kept so a repository that is still only on the forge can be named here.
pub const LARPCITY: &str = "https://git.larpcity.xyz";

/// The forge that publishes this repository, when it is not GitHub.
/// LarpCity moved back to GitHub, so a `larpcity/…` name is read from there.
/// `git.larpcity.xyz/larpcity/larp` is still accepted: `repo_name` turns it into `larpcity/larp`.
pub fn forge_of(repo: &str) -> Option<&'static str> {
    let _ = repo_name(repo);
    None
}

/// Where a release file for this repository is allowed to come from.
pub fn release_prefix(repo: &str) -> String {
    let repo = repo_name(repo);
    match forge_of(&repo) {
        Some(host) => format!("{host}/{repo}/releases/download/"),
        None => format!("https://github.com/{repo}/releases/download/"),
    }
}

/// The zip of one branch.
pub fn source_zip(repo: &str, branch: &str) -> String {
    let repo = repo_name(repo);
    match forge_of(&repo) {
        Some(host) => format!("{host}/{repo}/archive/{branch}.zip"),
        None => format!("https://codeload.github.com/{repo}/zip/refs/heads/{branch}"),
    }
}

/// `sha256` of `name` in a SHA256SUMS.txt (`hash  file` or `hash *file`).
fn sum_of(text: &str, name: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((hash, file)) = line.split_once(|c: char| c.is_whitespace()) else { continue };
        let file = file.trim().trim_start_matches('*');
        let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
        if file.eq_ignore_ascii_case(name) && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// One LarpCity repository, in the same shape as `github`.
#[allow(dead_code)]
fn forgejo(repo: &str, force: bool) -> Value {
    let host = LARPCITY;
    let repo = repo_name(repo);
    let name = format!("forge3-{}.json", repo.replace('/', "__"));
    let got = cached(&name, GITHUB_AGE, force, move || {
        let (code, body) = get(&format!("{host}/api/v1/repos/{repo}"), None)?;
        let info: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if code != 200 {
            return Ok(json!({ "status": code, "message": info.get("message") }));
        }
        // Two pages of the newest tags, tests included. The notes are long, so this waits
        // longer than a normal page. A cut-off answer is an error, not an empty list: an
        // empty list was being saved and the sheet then said the build had no releases.
        // Checksums are read when a file is installed.
        let mut releases = Vec::new();
        for page in 1..=2 {
            let Ok((rcode, rbody)) = get_for(&format!("{host}/api/v1/repos/{repo}/releases?limit=20&page={page}"), None, 90) else {
                if page == 1 {
                    return Err(format!("{host} did not answer"));
                }
                break;
            };
            if rcode != 200 {
                if page == 1 {
                    return Err(format!("{host} answered {rcode}"));
                }
                break;
            }
            let parsed: Value = serde_json::from_slice(&rbody).map_err(|_| format!("{host} sent a release list that was cut off"))?;
            let Some(list) = parsed.as_array() else {
                return Err(format!("{host} did not send a release list"));
            };
            let batch: Vec<Value> = list.iter().filter(|r| r.get("draft").and_then(|d| d.as_bool()) != Some(true)).map(trim_release).collect();
            let full = batch.len() == 20;
            releases.extend(batch);
            if !full {
                break;
            }
        }
        if releases.is_empty() {
            return Err(format!("{host} sent no releases"));
        }
        Ok(json!({
            "status": 200,
            "repo": {
                "branch": info.get("default_branch"),
                "pushed": info.get("updated_at"),
                "stars": info.get("stars_count"),
                "archived": info.get("archived"),
                "license": info.get("license").and_then(|l| l.as_str().map(Value::from).or_else(|| l.get("spdx_id").cloned())),
                "description": info.get("description"),
                "url": info.get("html_url"),
            },
            "releases": releases,
        }))
    });
    json!({ "data": got.value, "age": got.age, "error": got.error })
}

/// GitHub, or LarpCity's forge when that is where the repository lives now.
pub fn project(repo: &str, force: bool) -> Value {
    let repo = repo_name(repo);
    if forge_of(&repo).is_some() { forgejo(&repo, force) } else { github(&repo, force) }
}

pub fn github(repo: &str, force: bool) -> Value {
    let repo = repo_name(repo);
    let name = format!("gh2-{}.json", repo.replace('/', "__"));
    let got = cached(&name, GITHUB_AGE, force, move || {
        let (code, body) = get(&format!("https://api.github.com/repos/{repo}"), Some("application/vnd.github+json"))?;
        let info: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if code != 200 {
            // 404: gone or private. 451: taken down (DMCA). 403: GitHub's hourly limit.
            if code == 403 {
                return Err("GitHub's hourly limit for this PC is used up; try again later".into());
            }
            return Ok(json!({ "status": code, "message": info.get("message") }));
        }
        let (rcode, rbody) =
            get_for(&format!("https://api.github.com/repos/{repo}/releases?per_page=20"), Some("application/vnd.github+json"), 60)?;
        if rcode != 200 {
            return Err(format!("GitHub answered {rcode} for the release list"));
        }
        let parsed: Value = serde_json::from_slice(&rbody).map_err(|_| "GitHub sent a release list that was cut off".to_string())?;
        let Some(list) = parsed.as_array() else {
            return Err("GitHub did not send a release list".into());
        };
        let releases: Vec<Value> = list.iter().filter(|r| r.get("draft").and_then(|d| d.as_bool()) != Some(true)).map(trim_release).collect();
        Ok(json!({
            "status": 200,
            "repo": {
                "branch": info.get("default_branch"),
                "pushed": info.get("pushed_at"),
                "stars": info.get("stargazers_count"),
                "archived": info.get("archived"),
                "license": info.get("license").and_then(|l| l.get("spdx_id")),
                "description": info.get("description"),
                "url": info.get("html_url"),
            },
            "releases": releases,
        }))
    });
    json!({ "data": got.value, "age": got.age, "error": got.error })
}

#[tauri::command]
pub async fn github_info(repo: String, force: Option<bool>) -> Result<Value, String> {
    let repo = repo_name(&repo);
    if !valid_repo(&repo) {
        return Err("not a GitHub repository name".into());
    }
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || project(&repo, force)).await.map_err(|e| e.to_string())
}

/// The newest commit on a branch, as its full hash.
pub fn branch_commit(repo: &str, branch: &str) -> Option<String> {
    let repo = repo_name(repo);
    if !valid_repo(&repo) || !valid_ref(branch) {
        return None;
    }
    if forge_of(&repo).is_some() {
        let (code, body) = get(&format!("{LARPCITY}/api/v1/repos/{repo}/commits?sha={branch}&limit=1"), None).ok()?;
        let list: Value = serde_json::from_slice(&body).ok()?;
        let sha = list.as_array()?.first()?.get("sha")?.as_str()?.to_owned();
        return (code == 200 && sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha);
    }
    let (code, body) = get(&format!("https://api.github.com/repos/{repo}/commits/{branch}"), Some("application/vnd.github.sha")).ok()?;
    let sha = String::from_utf8(body).ok()?.trim().to_owned();
    (code == 200 && sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
}

/// PortWatch's flagged list includes this repository (from the cached tracker).
/// The copies group is re-uploads. A repository the race itself names is the
/// original, even when the scout also put that name in the copies list.
pub fn flagged(repo: &str) -> bool {
    let Some(tracker) = std::fs::read(cache_dir().join("portwatch-tracker.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
        return false;
    };
    let repo = repo_name(repo).to_ascii_lowercase();
    let hits: Vec<&Value> = tracker
        .get("flagged")
        .and_then(|f| f.as_array())
        .into_iter()
        .flatten()
        .filter(|group| {
            group
                .get("members")
                .and_then(|m| m.as_array())
                .into_iter()
                .flatten()
                .filter_map(|m| m.as_str())
                .any(|m| repo_name(m).to_ascii_lowercase() == repo)
        })
        .collect();
    if hits.is_empty() {
        return false;
    }
    if hits.iter().all(|group| group.get("id").and_then(|id| id.as_str()) == Some("copies")) && race_repo(&repo) {
        return false;
    }
    true
}

fn race_repo(repo: &str) -> bool {
    let Some(community) = std::fs::read(cache_dir().join("portwatch-community.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
        return false;
    };
    community
        .get("builds")
        .and_then(|b| b.as_object())
        .into_iter()
        .flatten()
        .filter_map(|(_, build)| build.get("repo").and_then(|r| r.as_str()))
        .any(|listed| repo_name(listed).to_ascii_lowercase() == repo)
}

const MODS: &str = "https://portwatch-vi.xyz/data/mods.json";

/// PortWatch's mod list (`data/mods.json`, what its Mods page shows): (value, age in s, error).
pub fn portwatch_mods(force: bool) -> (Value, u64, Option<String>) {
    let c = cached("portwatch-mods.json", PORTWATCH_AGE, force, || json_of(MODS));
    (c.value, c.age, c.error)
}

pub const GTAHUB: &str = "https://git.gtahub.st";

/// Releases on git.gtahub.st (Forgejo: the same fields as GitHub's), cached the same way.
pub fn gtahub(repo: &str, force: bool) -> Value {
    let name = format!("gtahub-{}.json", repo.replace('/', "__"));
    let repo = repo.to_owned();
    let got = cached(&name, GITHUB_AGE, force, move || {
        let (code, body) = get(&format!("{GTAHUB}/api/v1/repos/{repo}/releases?limit=8"), Some("application/json"))?;
        if code != 200 {
            return Ok(json!({ "status": code }));
        }
        let releases: Vec<Value> = serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter(|r| r.get("draft").and_then(|d| d.as_bool()) != Some(true))
            .map(trim_release)
            .collect();
        Ok(json!({ "status": 200, "releases": releases }))
    });
    json!({ "data": got.value, "age": got.age, "error": got.error })
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, Default)]
pub struct Asset {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, Default)]
pub struct Release {
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub published: Option<String>,
    #[serde(default)]
    pub prerelease: Option<bool>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

/// The releases in a cached `github()` or `gtahub()` answer, newest first.
pub fn releases_in(answer: &Value) -> Vec<Release> {
    answer
        .get("data")
        .and_then(|d| d.get("releases"))
        .and_then(|r| r.as_array())
        .map(|list| list.iter().filter_map(|r| serde_json::from_value(r.clone()).ok()).collect())
        .unwrap_or_default()
}

/// The sha256 a forge release lists for `asset`, from the checksum file beside it.
/// None when the release publishes no list, or this file is not on it.
pub fn release_sum(url: &str, asset: &str) -> Option<String> {
    let base = url.rsplit_once('/')?.0;
    if !base.to_ascii_lowercase().contains("/releases/download/") {
        return None;
    }
    let mut text = String::new();
    for name in ["SHA256SUMS.txt", "sha256.txt", "sha256-amd.txt"] {
        if let Ok(part) = text_of(&format!("{base}/{name}")) {
            text.push_str(&part);
            text.push('\n');
        }
    }
    sum_of(&text, asset)
}

/// Fetches a small text file (a checksum list).
pub fn text_of(url: &str) -> Result<String, String> {
    let (code, body) = get(url, None)?;
    if code != 200 {
        return Err(format!("{url} answered {code}"));
    }
    String::from_utf8(body).map_err(|e| e.to_string())
}

/// `branch_commit`, kept for an hour.
pub fn branch_commit_cached(repo: &str, branch: &str, force: bool) -> Option<String> {
    let repo = repo_name(repo);
    let name = format!("commit-{}-{}.json", repo.replace('/', "__"), branch.replace(['/', '\\'], "_"));
    let (repo, branch) = (repo.to_owned(), branch.to_owned());
    let got = cached(&name, GITHUB_AGE, force, move || {
        branch_commit(&repo, &branch).map(Value::String).ok_or_else(|| "no answer".to_owned())
    });
    got.value.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larpcity_is_the_forge() {
        assert_eq!(forge_of("larpcity/larp"), None);
        assert_eq!(forge_of("LarpCity/LarpCity-Neo"), None);
        assert_eq!(forge_of("git.larpcity.xyz/larpcity/larp"), None);
        assert_eq!(repo_name("git.larpcity.xyz/larpcity/larp"), "larpcity/larp");
        assert_eq!(repo_name("https://git.larpcity.xyz/larpcity/larp"), "larpcity/larp");
        assert_eq!(forge_of("Okaf6/TZ-VI-Launcher"), None);
        assert_eq!(release_prefix("git.larpcity.xyz/larpcity/larp"), "https://github.com/larpcity/larp/releases/download/");
        assert_eq!(release_prefix("larpcity/larp"), "https://github.com/larpcity/larp/releases/download/");
        assert_eq!(source_zip("larpcity/larpcity-neo", "main"), "https://codeload.github.com/larpcity/larpcity-neo/zip/refs/heads/main");
        assert_eq!(source_zip("iceboerg00/larp-amd", "main"), "https://codeload.github.com/iceboerg00/larp-amd/zip/refs/heads/main");
    }

    #[test]
    fn sums_line() {
        let text = "abc\n0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  larp-FULL.zip\n";
        assert_eq!(
            sum_of(text, "larp-FULL.zip").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
        assert!(sum_of(text, "other.zip").is_none());
    }
}
