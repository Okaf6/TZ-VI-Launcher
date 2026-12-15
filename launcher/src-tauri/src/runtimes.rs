//! The runtimes a build's own `scripts\get-runtimes.ps1` lists (Vodka and any
//! build that ships that script). The script is the source of the names, the
//! folders and the SHA-256. This page only checks the files and runs the script
//! for what is missing. Builds that pack their runtimes in the zip have no script,
//! so they have no list.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::AppHandle;

use crate::install::{self, Jobs};
use crate::CREATE_NO_WINDOW;

#[derive(Clone)]
struct ListedFile {
    name: String,
    sha256: String,
}

#[derive(Clone)]
struct Listed {
    id: String,
    label: String,
    /// Empty means the files sit beside the program.
    folder: String,
    files: Vec<ListedFile>,
}

#[derive(Serialize)]
pub struct RuntimeFile {
    name: String,
    ok: bool,
}

#[derive(Serialize)]
pub struct RuntimePart {
    id: String,
    label: String,
    folder: String,
    files: Vec<RuntimeFile>,
}

#[derive(Serialize)]
pub struct RuntimeList {
    /// The build ships `scripts\get-runtimes.ps1`.
    present: bool,
    verified: u32,
    total: u32,
    parts: Vec<RuntimePart>,
}

fn root_of(id: &str) -> Result<PathBuf, String> {
    let inst = install::load(id).ok_or("not installed")?;
    let app = install::build_dir(id).join("app");
    let exe = app.join(&inst.exe);
    Ok(exe.parent().map(|p| p.to_path_buf()).unwrap_or(app))
}

fn script_of(root: &Path) -> PathBuf {
    root.join("scripts").join("get-runtimes.ps1")
}

/// The component blocks of the build's script. A block starts at `Name = @{` and
/// holds a Label, an optional Folder, and `New-RuntimeFile 'file' 'sha256'` lines.
fn parse_script(text: &str) -> Vec<Listed> {
    let mut out = Vec::new();
    let mut cur: Option<Listed> = None;
    for line in text.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_suffix("= @{").or_else(|| t.strip_suffix("=@ {")) {
            if let Some(done) = cur.take() {
                if !done.files.is_empty() {
                    out.push(done);
                }
            }
            let id = rest.trim().trim_end_matches('=').trim();
            if id.chars().all(|c| c.is_ascii_alphanumeric()) && !id.is_empty() {
                cur = Some(Listed { id: id.to_owned(), label: id.to_owned(), folder: String::new(), files: Vec::new() });
            }
            continue;
        }
        let Some(part) = cur.as_mut() else { continue };
        if let Some(label) = quoted_after(t, "Label") {
            part.label = label;
        } else if let Some(folder) = quoted_after(t, "Folder") {
            part.folder = folder;
        } else if let Some(rest) = t.strip_prefix("(New-RuntimeFile ").or_else(|| t.strip_prefix("New-RuntimeFile ")) {
            let quotes = quotes(rest);
            if quotes.len() >= 2 && quotes[1].len() == 64 && quotes[1].chars().all(|c| c.is_ascii_hexdigit()) {
                part.files.push(ListedFile { name: quotes[0].clone(), sha256: quotes[1].to_ascii_lowercase() });
            }
        }
    }
    if let Some(done) = cur {
        if !done.files.is_empty() {
            out.push(done);
        }
    }
    out
}

fn quoted_after(line: &str, key: &str) -> Option<String> {
    let rest = line.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim_start();
    quotes(rest).into_iter().next()
}

fn quotes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find('\'') {
        let after = &rest[a + 1..];
        let Some(b) = after.find('\'') else { break };
        out.push(after[..b].to_owned());
        rest = &after[b + 1..];
    }
    out
}

fn file_sha256(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Some(format!("{:x}", hash.finalize()))
}

fn list_now(id: &str) -> Result<RuntimeList, String> {
    if !install::valid_id(id) {
        return Err("not a build".into());
    }
    let root = root_of(id)?;
    let script = script_of(&root);
    if !script.is_file() {
        return Ok(RuntimeList { present: false, verified: 0, total: 0, parts: Vec::new() });
    }
    let text = std::fs::read_to_string(&script).map_err(|e| e.to_string())?;
    let listed = parse_script(&text);
    let mut verified = 0u32;
    let mut total = 0u32;
    let parts = listed
        .into_iter()
        .map(|part| {
            let dir = if part.folder.is_empty() { root.clone() } else { root.join(&part.folder) };
            let files = part
                .files
                .into_iter()
                .map(|f| {
                    total += 1;
                    let path = dir.join(&f.name);
                    let ok = file_sha256(&path).is_some_and(|h| h == f.sha256);
                    if ok {
                        verified += 1;
                    }
                    RuntimeFile { name: f.name, ok }
                })
                .collect();
            RuntimePart { id: part.id, label: part.label, folder: part.folder, files }
        })
        .collect();
    Ok(RuntimeList { present: true, verified, total, parts })
}

#[tauri::command]
pub async fn runtime_status(id: String) -> Result<RuntimeList, String> {
    tauri::async_runtime::spawn_blocking(move || list_now(&id)).await.map_err(|e| e.to_string())?
}

/// Runs the script for every component it lists. Play uses this before the first start.
pub(crate) fn install_listed(root: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(script_of(root)).map_err(|_| "this build has no runtime script".to_owned())?;
    let names: Vec<String> = parse_script(&text).into_iter().map(|p| p.id).collect();
    run_script(root, &names)
}

/// Runs the build's script for these component names only.
pub(crate) fn install_components(root: &Path, names: &[String]) -> Result<(), String> {
    run_script(root, names)
}

/// A path inside a PowerShell `-Command` string. Single quotes, with `'` doubled.
fn ps_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

/// Vodka's `get-runtimes.ps1` declares `-Components` as a string array with a
/// ValidateSet. Typed in PowerShell, `D3D12,DLSS,SDL3` is that array. Passed with
/// `-File`, the same text is one string and the script refuses it. `-Command`
/// parses the commas the way the script's own examples do.
fn runtime_command(script: &Path, root: &Path, components: &[String]) -> Result<String, String> {
    let mut names = Vec::new();
    for name in components {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric()) || names.iter().any(|n: &String| n == name) {
            continue;
        }
        names.push(name.clone());
    }
    if names.is_empty() {
        return Err("this build's script lists no runtimes".into());
    }
    Ok(format!("& {} -Destination {} -Components {}", ps_quote(script), ps_quote(root), names.join(",")))
}

fn run_script(root: &Path, components: &[String]) -> Result<(), String> {
    let script = script_of(root);
    if !script.is_file() {
        return Err("this build has no runtime script".into());
    }
    let command = runtime_command(&script, root, components)?;
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command"]).arg(&command);
    let out = cmd
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("could not run the runtime script: {e}"))?;
    if out.status.success() {
        let _ = std::fs::write(root.join("runtimes.ok"), b"ok");
        return Ok(());
    }
    let mut text = String::from_utf8_lossy(&out.stderr).to_string();
    if text.trim().is_empty() {
        text = String::from_utf8_lossy(&out.stdout).to_string();
    }
    let tail: String = text.trim().chars().rev().take(400).collect::<String>().chars().rev().collect();
    Err(if tail.is_empty() { "The runtime script failed.".into() } else { format!("The runtime script failed. {tail}") })
}

/// Downloads one component, or every component the script lists when `component` is empty.
#[tauri::command]
pub fn runtime_install(app: AppHandle, jobs: tauri::State<Jobs>, id: String, component: String) -> Result<String, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    let component = component.trim().to_owned();
    if !component.is_empty() && !component.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("not a runtime this build lists".into());
    }
    let root = root_of(&id)?;
    let text = std::fs::read_to_string(script_of(&root)).map_err(|_| "this build has no runtime script".to_owned())?;
    let listed = parse_script(&text);
    if !component.is_empty() && !listed.iter().any(|p| p.id.eq_ignore_ascii_case(&component)) {
        return Err("not a runtime this build lists".into());
    }
    let job = format!("runtimes-{id}");
    let names: Vec<String> = if component.is_empty() { listed.iter().map(|p| p.id.clone()).collect() } else { vec![component.clone()] };
    let which = if component.is_empty() { "the missing runtimes".to_owned() } else { component };
    install::start_job(&app, &jobs, &job, move |r| {
        r.send("download", &format!("Installing {which}"), 0, 0);
        run_script(&root, &names)?;
        Ok("Runtimes installed".into())
    })?;
    Ok(job)
}

/// Copies a file the user picked when its SHA-256 is one the script lists.
#[tauri::command]
pub async fn runtime_import(id: String) -> Result<RuntimeList, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    let picked = tauri::async_runtime::spawn_blocking(|| rfd::FileDialog::new().set_title("A runtime file from this build's list").pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked else { return list_now(&id) };
    let root = root_of(&id)?;
    let text = std::fs::read_to_string(script_of(&root)).map_err(|_| "this build has no runtime script".to_owned())?;
    let hash = file_sha256(&path).ok_or("that file could not be read")?;
    let listed = parse_script(&text);
    let found = listed.iter().find_map(|part| {
        part.files.iter().find(|f| f.sha256 == hash).map(|f| (part.folder.clone(), f.name.clone()))
    });
    let Some((folder, name)) = found else {
        return Err("That file's SHA-256 is not one this build's runtime script lists.".into());
    };
    let dir = if folder.is_empty() { root } else { root.join(folder) };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&name);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::copy(&path, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    list_now(&id)
}

#[tauri::command]
pub fn runtime_folder(id: String, component: String) -> Result<bool, String> {
    let root = root_of(&id)?;
    let text = std::fs::read_to_string(script_of(&root)).map_err(|_| "this build has no runtime script".to_owned())?;
    let listed = parse_script(&text);
    let dir = if component.is_empty() {
        root
    } else {
        let part = listed.iter().find(|p| p.id.eq_ignore_ascii_case(&component)).ok_or("not a runtime this build lists")?;
        if part.folder.is_empty() { root } else { root.join(&part.folder) }
    };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Command::new("explorer").arg(&dir).spawn().map(|_| true).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_lists_the_files_and_their_hashes() {
        let text = r#"
    D3D12 = @{
        Label = 'Microsoft Direct3D 12 Agility SDK 1.620.2'
        Folder = 'D3D12'
        Files = @(
            (New-RuntimeFile 'D3D12Core.dll' '70A6D47D335B4A15180544C01A35B84474522A369DC582D85FE057313A3AEAA0' 'build/native/bin/x64/D3D12Core.dll')
        )
    }
    SDL3 = @{
        Label = 'SDL3 3.4.20'
        Files = @(
            (New-RuntimeFile 'SDL3.dll' '66844F10251CC1C10619ED5D8E4E3224F564900EE6D69BA87D63DE782ADDAE40')
        )
    }
"#;
        let parts = parse_script(text);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].id, "D3D12");
        assert_eq!(parts[0].folder, "D3D12");
        assert_eq!(parts[0].files[0].name, "D3D12Core.dll");
        assert_eq!(parts[0].files[0].sha256, "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0");
        assert_eq!(parts[1].id, "SDL3");
        assert!(parts[1].folder.is_empty());
        assert_eq!(parts[1].files[0].name, "SDL3.dll");
    }

    #[test]
    fn components_are_a_powershell_array() {
        let script = Path::new(r"C:\builds\vodka\scripts\get-runtimes.ps1");
        let root = Path::new(r"C:\builds\vodka");
        let names = ["D3D12", "DLSS", "XeSS", "XeSS", "SDL3", "not-a-name"].map(str::to_owned);
        let command = runtime_command(script, root, &names).unwrap();
        assert_eq!(
            command,
            "& 'C:\\builds\\vodka\\scripts\\get-runtimes.ps1' -Destination 'C:\\builds\\vodka' -Components D3D12,DLSS,XeSS,SDL3"
        );
    }
}
