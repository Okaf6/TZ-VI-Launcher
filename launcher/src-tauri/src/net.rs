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

/// The repository as PortWatch writes it, with a page URL or `github.com/` taken off.
/// A host stays in the name (`codefloe.com/owner/name`, `rad:…@node`), so two hosts
/// with the same owner and name stay different repositories. LarpCity's old forge
/// prefix is dropped: that project publishes on GitHub again.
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

fn part_ok(p: &str) -> bool {
    !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

fn host_ok(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host.contains('.')
        && !host.starts_with('.')
        && !host.ends_with('.')
        && host != "localhost"
        && !host.chars().all(|c| c.is_ascii_digit() || c == '.')
        && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Where a repository lives. `owner/name` is GitHub. `host/owner/name` is that host.
/// `rad:id` or `rad:id@node` is Radicle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    GitHub { repo: String },
    Forge { host: String, repo: String },
    GitLab { repo: String },
    Radicle { rid: String, node: String },
}

pub fn source_of(repo: &str) -> Option<Source> {
    let repo = repo_name(repo);
    if let Some(rest) = repo.strip_prefix("rad:") {
        let (rid, node) = rest.split_once('@').unwrap_or((rest, "iris.radicle.network"));
        let rid_ok = rid.starts_with('z') && rid.len() >= 20 && rid.chars().all(|c| c.is_ascii_alphanumeric());
        if rid_ok && host_ok(node) {
            return Some(Source::Radicle { rid: format!("rad:{rid}"), node: node.to_ascii_lowercase() });
        }
        return None;
    }
    let parts: Vec<&str> = repo.split('/').collect();
    match parts.as_slice() {
        [owner, name] if part_ok(owner) && part_ok(name) => Some(Source::GitHub { repo: format!("{owner}/{name}") }),
        [host, owner, name] if host_ok(host) && part_ok(owner) && part_ok(name) => {
            let host = host.to_ascii_lowercase();
            let path = format!("{owner}/{name}");
            if host == "gitlab.com" {
                Some(Source::GitLab { repo: path })
            } else {
                Some(Source::Forge { host, repo: path })
            }
        }
        _ => None,
    }
}

/// A repository the launcher can ask about: GitHub, a forge host, GitLab, or Radicle.
pub fn valid_repo(repo: &str) -> bool {
    source_of(repo).is_some()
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

/// The forge host that publishes this repository, when it is not GitHub.
/// LarpCity moved back to GitHub, so a `larpcity/…` name is read from there.
pub fn forge_of(repo: &str) -> Option<String> {
    match source_of(repo) {
        Some(Source::Forge { host, .. }) => Some(host),
        _ => None,
    }
}

/// Where a release file for this repository is allowed to come from, when the
/// host uses the usual `/releases/download/` path. Radicle and GitLab name the
/// file on the release itself; `listed_release` checks those.
pub fn release_prefix(repo: &str) -> String {
    match source_of(repo) {
        Some(Source::Forge { host, repo }) => format!("https://{host}/{repo}/releases/download/"),
        Some(Source::GitHub { repo }) => format!("https://github.com/{repo}/releases/download/"),
        Some(Source::GitLab { repo }) => format!("https://gitlab.com/{repo}/-/"),
        Some(Source::Radicle { .. }) | None => String::new(),
    }
}

/// The zip of one branch.
pub fn source_zip(repo: &str, branch: &str) -> String {
    match source_of(repo) {
        Some(Source::Forge { host, repo }) => format!("https://{host}/{repo}/archive/{branch}.zip"),
        Some(Source::GitLab { repo }) => {
            let name = repo.rsplit('/').next().unwrap_or("source");
            format!("https://gitlab.com/{repo}/-/archive/{branch}/{name}-{branch}.zip")
        }
        Some(Source::Radicle { rid, node }) => format!("https://{node}/api/v1/repos/{}/archive/{branch}.zip", rid.trim_start_matches("rad:")),
        Some(Source::GitHub { repo }) => format!("https://codeload.github.com/{repo}/zip/refs/heads/{branch}"),
        None => format!("https://codeload.github.com/{}/zip/refs/heads/{branch}", repo_name(repo)),
    }
}

fn cache_name(repo: &str) -> Option<String> {
    Some(match source_of(repo)? {
        Source::GitHub { repo } => format!("gh2-{}.json", repo.replace('/', "__")),
        Source::Forge { host, repo } => format!("forge4-{}-{}.json", host.replace('.', "_"), repo.replace('/', "__")),
        Source::GitLab { repo } => format!("gitlab-{}.json", repo.replace('/', "__")),
        Source::Radicle { rid, .. } => format!("rad-{}.json", rid.trim_start_matches("rad:")),
    })
}

/// True when `url` is a file this repository's own cached release list named.
/// Reads the cache the sheet already filled, so install does not ask the network again.
pub fn listed_release(repo: &str, url: &str, asset: &str) -> bool {
    if asset.contains(['/', '\\']) || asset.contains("..") || !url.starts_with("https://") || url.contains([' ', '"', '\n']) {
        return false;
    }
    let Some(name) = cache_name(repo) else { return false };
    let Some(value) = std::fs::read(cache_dir().join(name)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
        return false;
    };
    value
        .get("releases")
        .and_then(|r| r.as_array())
        .into_iter()
        .flatten()
        .any(|r| {
            r.get("assets").and_then(|a| a.as_array()).into_iter().flatten().any(|a| {
                a.get("name").and_then(|n| n.as_str()) == Some(asset) && a.get("url").and_then(|u| u.as_str()) == Some(url)
            })
        })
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

fn windows_file(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    (n.ends_with(".zip") || n.ends_with(".7z") || n.ends_with(".exe")) && !["linux", "proton", "macos", "darwin"].iter().any(|w| n.contains(w))
}

/// A release on the named host with no Windows file: the same owner, name and tag
/// on git.gtahub.st, when that project publishes the file there. Codefloe limits
/// downloads, and some builds put the Windows zip on GTA Hub under the same name.
fn fill_from_gtahub(owner_repo: &str, releases: &mut [Value]) {
    let needs = releases.iter().any(|r| {
        r.get("assets").and_then(|a| a.as_array()).is_none_or(|a| !a.iter().any(|x| x.get("name").and_then(|n| n.as_str()).is_some_and(windows_file)))
    });
    if !needs {
        return;
    }
    let hub = gtahub(owner_repo, false);
    let extra = releases_in(&hub);
    for release in releases.iter_mut() {
        let has = release.get("assets").and_then(|a| a.as_array()).is_some_and(|a| a.iter().any(|x| x.get("name").and_then(|n| n.as_str()).is_some_and(windows_file)));
        if has {
            continue;
        }
        let tag = release.get("tag").and_then(|t| t.as_str()).unwrap_or("");
        let Some(found) = extra.iter().find(|r| r.tag == tag) else { continue };
        let prefix = format!("{GTAHUB}/{owner_repo}/releases/download/");
        let assets: Vec<Value> = found
            .assets
            .iter()
            .filter(|a| a.url.to_ascii_lowercase().starts_with(&prefix.to_ascii_lowercase()))
            .map(|a| json!({ "name": a.name, "size": a.size, "url": a.url, "digest": a.digest, "downloads": 0 }))
            .collect();
        if !assets.is_empty() {
            release["assets"] = Value::Array(assets);
        }
    }
}

/// One Forgejo or Gitea repository, in the same shape as `github`.
fn forgejo(host: &str, repo: &str, force: bool) -> Value {
    let name = format!("forge4-{}-{}.json", host.replace('.', "_"), repo.replace('/', "__"));
    let host = host.to_owned();
    let repo = repo.to_owned();
    let got = cached(&name, GITHUB_AGE, force, move || {
        let host_url = format!("https://{host}");
        let (code, body) = get(&format!("{host_url}/api/v1/repos/{repo}"), None)?;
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
            let Ok((rcode, rbody)) = get_for(&format!("{host_url}/api/v1/repos/{repo}/releases?limit=20&page={page}"), None, 90) else {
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
        if host != "git.gtahub.st" {
            fill_from_gtahub(&repo, &mut releases);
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

fn gitlab(repo: &str, force: bool) -> Value {
    let name = format!("gitlab-{}.json", repo.replace('/', "__"));
    let repo = repo.to_owned();
    let got = cached(&name, GITHUB_AGE, force, move || {
        let id = repo.replace('/', "%2F");
        let (code, body) = get(&format!("https://gitlab.com/api/v4/projects/{id}"), None)?;
        let info: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if code != 200 {
            return Ok(json!({ "status": code, "message": info.get("message") }));
        }
        let (rcode, rbody) = get_for(&format!("https://gitlab.com/api/v4/projects/{id}/releases?per_page=20"), None, 60)?;
        if rcode != 200 {
            return Err(format!("GitLab answered {rcode} for the release list"));
        }
        let parsed: Value = serde_json::from_slice(&rbody).map_err(|_| "GitLab sent a release list that was cut off".to_string())?;
        let Some(list) = parsed.as_array() else {
            return Err("GitLab did not send a release list".into());
        };
        let releases: Vec<Value> = list.iter().map(trim_gitlab).collect();
        Ok(json!({
            "status": 200,
            "repo": {
                "branch": info.get("default_branch"),
                "pushed": info.get("last_activity_at"),
                "stars": info.get("star_count"),
                "archived": info.get("archived"),
                "license": Value::Null,
                "description": info.get("description"),
                "url": info.get("web_url"),
            },
            "releases": releases,
        }))
    });
    json!({ "data": got.value, "age": got.age, "error": got.error })
}

fn trim_gitlab(r: &Value) -> Value {
    let mut assets = Vec::new();
    if let Some(links) = r.get("assets").and_then(|a| a.get("links")).and_then(|l| l.as_array()) {
        for link in links {
            let url = link.get("direct_asset_url").or_else(|| link.get("url")).and_then(|u| u.as_str()).unwrap_or("");
            let url = url.replace("/-/blob/", "/-/raw/");
            let name = link.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let file = url.rsplit('/').next().unwrap_or(name);
            if url.starts_with("https://gitlab.com/") && !file.is_empty() {
                assets.push(json!({ "name": file, "size": 0, "url": url, "digest": Value::Null, "downloads": 0 }));
            }
        }
    }
    let body: String = r.get("description").and_then(|b| b.as_str()).unwrap_or("").chars().take(3000).collect();
    json!({
        "tag": r.get("tag_name"),
        "name": r.get("name"),
        "published": r.get("released_at"),
        "prerelease": r.get("upcoming_release"),
        "url": r.get("_links").and_then(|l| l.get("self")),
        "body": body,
        "assets": assets,
    })
}

fn radicle(rid: &str, node: &str, force: bool) -> Value {
    let name = format!("rad-{}.json", rid.trim_start_matches("rad:"));
    let rid = rid.to_owned();
    let node = node.to_owned();
    let got = cached(&name, GITHUB_AGE, force, move || {
        let id = rid.trim_start_matches("rad:");
        let mut nodes = vec![node.clone()];
        if node != "iris.radicle.network" {
            nodes.push("iris.radicle.network".into());
        }
        let mut info = Value::Null;
        let mut used = node.clone();
        let mut last = String::from("Radicle did not answer");
        for host in &nodes {
            match get(&format!("https://{host}/api/v1/repos/{id}"), None) {
                Ok((200, body)) => {
                    info = serde_json::from_slice(&body).unwrap_or(Value::Null);
                    used = host.clone();
                    last.clear();
                    break;
                }
                Ok((code, _)) => last = format!("{host} answered {code}"),
                Err(e) => last = e,
            }
        }
        if !last.is_empty() {
            return Err(last);
        }
        let (rcode, rbody) = get_for(&format!("https://{used}/api/v1/repos/{id}/releases"), None, 40)?;
        if rcode != 200 {
            return Err(format!("{used} answered {rcode} for the release list"));
        }
        let parsed: Value = serde_json::from_slice(&rbody).map_err(|_| "Radicle sent a release list that was cut off".to_string())?;
        let list = parsed.as_array().cloned().unwrap_or_default();
        let releases: Vec<Value> = list.iter().map(trim_radicle).collect();
        let project = info.get("payloads").and_then(|p| p.get("xyz.radicle.project")).and_then(|p| p.get("data"));
        Ok(json!({
            "status": 200,
            "repo": {
                "branch": info.get("defaultBranch").and_then(|b| b.as_str()).map(|b| b.trim_start_matches("refs/heads/")).unwrap_or("main"),
                "pushed": Value::Null,
                "stars": 0,
                "archived": false,
                "license": Value::Null,
                "description": project.and_then(|p| p.get("description")),
                "url": format!("https://radicle.network/nodes/{used}/{rid}"),
            },
            "releases": releases,
        }))
    });
    json!({ "data": got.value, "age": got.age, "error": got.error })
}

fn trim_radicle(r: &Value) -> Value {
    let tag = r
        .get("tagName")
        .and_then(|t| t.as_str())
        .filter(|t| !t.is_empty())
        .or_else(|| r.get("title").and_then(|t| t.as_str()))
        .unwrap_or("release");
    let mut assets = Vec::new();
    if let Some(list) = r.get("artifacts").and_then(|a| a.as_array()) {
        for art in list {
            let name = art.get("name").and_then(|n| n.as_str()).unwrap_or("");
            let size = art.get("metadata").and_then(|m| m.get("sizeBytes")).and_then(|s| s.as_u64()).unwrap_or(0);
            let url = art
                .get("locations")
                .and_then(|l| l.as_array())
                .into_iter()
                .flatten()
                .filter_map(|loc| loc.get("url").and_then(|u| u.as_str()))
                .find(|u| u.starts_with("https://") && !u.contains([' ', '"']));
            if let Some(url) = url {
                if !name.is_empty() && !name.contains(['/', '\\']) {
                    assets.push(json!({ "name": name, "size": size, "url": url, "digest": Value::Null, "downloads": 0 }));
                }
            }
        }
    }
    let published = r.get("createdAt").and_then(|t| t.as_i64()).map(|t| t.to_string());
    json!({
        "tag": tag,
        "name": r.get("title"),
        "published": published,
        "prerelease": false,
        "url": Value::Null,
        "body": "",
        "assets": assets,
    })
}

/// The repository PortWatch named, from the host that name points at.
pub fn project(repo: &str, force: bool) -> Value {
    match source_of(repo) {
        Some(Source::Forge { host, repo }) => forgejo(&host, &repo, force),
        Some(Source::GitLab { repo }) => gitlab(&repo, force),
        Some(Source::Radicle { rid, node }) => radicle(&rid, &node, force),
        Some(Source::GitHub { repo }) => github(&repo, force),
        None => json!({ "data": Value::Null, "age": 0, "error": "not a repository the launcher can read" }),
    }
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
        return Err("not a repository the launcher can read".into());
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
    match source_of(&repo)? {
        Source::Forge { host, repo } => {
            let (code, body) = get(&format!("https://{host}/api/v1/repos/{repo}/commits?sha={branch}&limit=1"), None).ok()?;
            let list: Value = serde_json::from_slice(&body).ok()?;
            let sha = list.as_array()?.first()?.get("sha")?.as_str()?.to_owned();
            (code == 200 && sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
        }
        Source::GitLab { repo } => {
            let id = repo.replace('/', "%2F");
            let (code, body) = get(&format!("https://gitlab.com/api/v4/projects/{id}/repository/commits/{branch}"), None).ok()?;
            let info: Value = serde_json::from_slice(&body).ok()?;
            let sha = info.get("id")?.as_str()?.to_owned();
            (code == 200 && sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
        }
        Source::Radicle { rid, node } => {
            let id = rid.trim_start_matches("rad:");
            let (code, body) = get(&format!("https://{node}/api/v1/repos/{id}"), None).ok()?;
            let info: Value = serde_json::from_slice(&body).ok()?;
            let sha = info.get("payloads")?.get("xyz.radicle.project")?.get("meta")?.get("head")?.as_str()?.to_owned();
            (code == 200 && sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
        }
        Source::GitHub { repo } => {
            let (code, body) = get(&format!("https://api.github.com/repos/{repo}/commits/{branch}"), Some("application/vnd.github.sha")).ok()?;
            let sha = String::from_utf8(body).ok()?.trim().to_owned();
            (code == 200 && sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit())).then_some(sha)
        }
    }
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

const MODS: &str = "https://portwatch-vi.xyz/api/mods";

/// PortWatch's mod list (`/api/mods`): (value, age in s, error).
pub fn portwatch_mods(force: bool) -> (Value, u64, Option<String>) {
    let c = cached("portwatch-mods-api.json", PORTWATCH_AGE, force, || json_of(MODS));
    (c.value, c.age, c.error)
}

const AMERICASM: &str = "https://americasm.tech/v1/directory";
/// Player counts change by the minute.
const SERVERS_AGE: Duration = Duration::from_secs(60);

/// AmericasM's public servers: (value, age in s, error).
pub fn americasm(force: bool) -> (Value, u64, Option<String>) {
    let c = cached("americasm-servers.json", SERVERS_AGE, force, || json_of(AMERICASM));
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
    let safe: String = repo.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '.' { c } else { '_' }).collect();
    let name = format!("commit-{}-{}.json", safe, branch.replace(['/', '\\'], "_"));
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
        assert_eq!(forge_of("codefloe.com/ClemEsBot1/vodka-continued").as_deref(), Some("codefloe.com"));
        assert!(valid_repo("rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b@iris.radicle.network"));
        assert!(valid_repo("gitlab.com/rdtg/propeller-hat-mod"));
        assert!(!valid_repo("localhost/owner/name"));
        assert_eq!(release_prefix("codefloe.com/ClemEsBot1/vodka-continued"), "https://codefloe.com/ClemEsBot1/vodka-continued/releases/download/");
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
