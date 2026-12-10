//! Release notes: the launcher's own (Okaf6/TZ-VI-Launcher) and each installed release build's,
//! from the GitHub answers the launcher already caches. A note is shown once after an update;
//! the window marks it seen. On the first check ever, what is installed then counts as seen.

use serde::Serialize;

use crate::{install, net, play};

pub const LAUNCHER_REPO: &str = "Okaf6/TZ-VI-Launcher";

#[derive(Serialize, Clone)]
pub struct Note {
    /// `launcher:<tag>` or `build:<id>:<tag>`.
    key: String,
    /// "launcher" or "build".
    kind: &'static str,
    /// The build's id ("" for the launcher).
    build: String,
    /// The launcher's or the build's name.
    title: String,
    repo: String,
    tag: String,
    name: String,
    published: String,
    body: String,
    url: String,
    /// This is the version installed now.
    installed: bool,
}

fn note(kind: &'static str, build: &str, title: &str, repo: &str, r: &net::Release, installed: bool) -> Note {
    let key = if kind == "launcher" { format!("launcher:{}", r.tag) } else { format!("build:{build}:{}", r.tag) };
    Note {
        key,
        kind,
        build: build.to_owned(),
        title: title.to_owned(),
        repo: repo.to_owned(),
        tag: r.tag.clone(),
        name: r.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| r.tag.clone()),
        published: r.published.clone().unwrap_or_default(),
        body: r.body.clone().unwrap_or_default(),
        url: r.url.clone().filter(|u| {
            let u = u.to_ascii_lowercase();
            u.starts_with("https://github.com/") || u.starts_with("https://git.larpcity.xyz/")
        }).unwrap_or_default(),
        installed,
    }
}

fn launcher_tag_matches(tag: &str) -> bool {
    let v = env!("CARGO_PKG_VERSION");
    tag == v || tag.strip_prefix('v') == Some(v)
}

/// The notes for what is installed now.
fn current(force: bool) -> Vec<Note> {
    let mut out = Vec::new();
    let releases = net::releases_in(&net::github(LAUNCHER_REPO, force));
    if let Some(r) = releases.iter().find(|r| launcher_tag_matches(&r.tag)) {
        out.push(note("launcher", "", "TZ-VI Launcher", LAUNCHER_REPO, r, true));
    }
    for i in install::installed() {
        if i.kind != "release" || !net::valid_repo(&i.repo) || net::flagged(&i.repo) {
            continue;
        }
        let releases = net::releases_in(&net::project(&i.repo, force));
        if let Some(r) = releases.iter().find(|r| r.tag == i.version) {
            out.push(note("build", &i.id, &i.name, &i.repo, r, true));
        }
    }
    out
}

/// Notes for updates not shown yet.
#[tauri::command]
pub async fn notes_pending() -> Result<Vec<Note>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let notes = current(false);
        let mut c = play::config();
        if !c.notes_ready {
            c.seen_notes.extend(notes.iter().map(|n| n.key.clone()));
            c.notes_ready = true;
            play::save_config(&c)?;
            return Ok(Vec::new());
        }
        Ok(notes.into_iter().filter(|n| !n.body.trim().is_empty() && !c.seen_notes.contains(&n.key)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Marks notes as shown. Keys are checked for shape only; the newest 400 are kept.
#[tauri::command]
pub fn notes_seen(keys: Vec<String>) -> Result<(), String> {
    let mut c = play::config();
    for k in keys {
        let ok = k.len() <= 200 && (k.starts_with("launcher:") || k.starts_with("build:")) && !k.contains(['\n', '\r']);
        if ok && !c.seen_notes.contains(&k) {
            c.seen_notes.push(k);
        }
    }
    let extra = c.seen_notes.len().saturating_sub(400);
    c.seen_notes.drain(..extra);
    c.notes_ready = true;
    play::save_config(&c)
}

/// The newest releases' notes (up to 8): the launcher's (`id` empty) or an installed build's.
#[tauri::command]
pub async fn release_notes(id: Option<String>, force: Option<bool>) -> Result<Vec<Note>, String> {
    let id = id.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let force = force.unwrap_or(false);
        if id.is_empty() {
            let releases = net::releases_in(&net::github(LAUNCHER_REPO, force));
            return Ok(releases.iter().map(|r| note("launcher", "", "TZ-VI Launcher", LAUNCHER_REPO, r, launcher_tag_matches(&r.tag))).collect());
        }
        if !install::valid_id(&id) {
            return Err("not a build".to_owned());
        }
        let i = install::load(&id).ok_or("not installed")?;
        if !net::valid_repo(&i.repo) {
            return Ok(Vec::new());
        }
        let releases = net::releases_in(&net::project(&i.repo, force));
        Ok(releases.iter().map(|r| note("build", &i.id, &i.name, &i.repo, r, i.kind == "release" && r.tag == i.version)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}
