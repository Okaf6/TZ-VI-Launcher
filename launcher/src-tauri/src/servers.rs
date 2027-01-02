//! The public servers of AmericasM (https://americasm.tech), a multiplayer program of its own:
//! the list, whether it is installed here, and joining a server. The launcher only hands
//! AmericasM an `americasm://connect/<server id>` link; it ships and downloads nothing of it.
//! Server owners write the names and descriptions, so they are cut to one plain line here,
//! and only an id of the known form gets into the link.

use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use serde::Serialize;
use serde_json::Value;

use crate::{net, play, AppState, CREATE_NO_WINDOW};

const MAX_SERVERS: usize = 300;

#[derive(Serialize)]
pub struct Servers {
    servers: Vec<Server>,
    /// Windows has a program for AmericasM's links.
    installed: bool,
    age: u64,
    error: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Server {
    id: String,
    name: String,
    about: String,
    tags: Vec<String>,
    players: u64,
    /// 0 when the server does not say.
    max: u64,
    whitelist: bool,
}

/// `cta:` and 32 lowercase hex digits.
fn id_ok(id: &str) -> bool {
    id.strip_prefix("cta:").is_some_and(|hex| hex.len() == 32 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

fn join_link(id: &str) -> Option<String> {
    id_ok(id).then(|| format!("americasm://connect/{id}"))
}

/// One line without control or text-direction characters, at most `max` characters.
fn line(v: &Value, max: usize) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let text = v.as_str().unwrap_or("").replace(odd, " ");
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= max {
        return text;
    }
    let cut: String = text.chars().take(max - 1).collect();
    format!("{}…", cut.trim_end())
}

fn server(v: &Value) -> Option<Server> {
    let id = v["server_id"].as_str().filter(|id| id_ok(id))?.to_owned();
    let name = Some(line(&v["name"], 80)).filter(|n| !n.is_empty())?;
    let count = |key: &str| v[key].as_u64().unwrap_or(0).min(100_000);
    let tags = v["tags"].as_array().map(Vec::as_slice).unwrap_or_default();
    Some(Server {
        id,
        name,
        about: line(&v["description"], 300),
        tags: tags.iter().map(|t| line(t, 24)).filter(|t| !t.is_empty()).take(6).collect(),
        players: count("players"),
        max: count("max_players"),
        whitelist: v["whitelisted"].as_bool() == Some(true),
    })
}

/// Most players first, then the servers open to everyone, then by name. Odd entries are left out.
fn listed(answer: &Value) -> Vec<Server> {
    let mut seen = HashSet::new();
    let all = answer.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut out: Vec<Server> = all.iter().filter_map(server).filter(|s| seen.insert(s.id.clone())).collect();
    out.sort_by_cached_key(|s| (std::cmp::Reverse(s.players), s.whitelist, s.name.to_lowercase()));
    out.truncate(MAX_SERVERS);
    out
}

/// The program in a link command such as `"C:\...\AmericasM.exe" --connect-uri "%1"`.
fn command_exe(command: &str) -> Option<&str> {
    command.trim_start().strip_prefix('"')?.split('"').next().filter(|p| !p.is_empty())
}

/// The command Windows runs for `americasm://` links, if there is one.
fn link_command() -> Option<String> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CLASSES_ROOT, RRF_RT_REG_SZ};
    let key: Vec<u16> = r"americasm\shell\open\command".encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 2048];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: a zero-ended key name, the key's default value, and a buffer of `size` bytes.
    let rc = unsafe { RegGetValueW(HKEY_CLASSES_ROOT, key.as_ptr(), std::ptr::null(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    (rc == 0).then(|| String::from_utf16_lossy(&buf[..end]))
}

fn installed() -> bool {
    link_command().as_deref().and_then(command_exe).is_some_and(|exe| Path::new(exe).is_file())
}

#[tauri::command]
pub async fn servers_list(force: Option<bool>) -> Servers {
    let force = force.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || {
        let (answer, age, error) = net::americasm(force);
        Servers { servers: listed(&answer), installed: installed(), age, error }
    })
    .await
    .unwrap_or(Servers { servers: Vec::new(), installed: false, age: 0, error: Some("could not read".into()) })
}

/// Opens the installed AmericasM on that server. It starts the game itself, so not while a
/// build runs from here.
#[tauri::command]
pub fn server_join(state: tauri::State<AppState>, id: String) -> Result<(), String> {
    let link = join_link(&id).ok_or("not a server on the list")?;
    if play::running_id(&state).is_some() {
        return Err("Close the game first: AmericasM starts it itself.".into());
    }
    if !installed() {
        return Err("AmericasM is not installed.".into());
    }
    Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", &link])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn id(digit: char) -> String {
        format!("cta:{}", digit.to_string().repeat(32))
    }

    #[test]
    fn only_a_real_id_gets_into_the_link() {
        assert_eq!(join_link(&id('a')), Some(format!("americasm://connect/{}", id('a'))));
        for bad in ["", "cta:", "cta:abc", "x\" --other", &id('A'), &id('g'), &format!("{}\n", id('a')), &format!("{}a", id('a'))] {
            assert_eq!(join_link(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn owners_text_is_one_short_plain_line() {
        assert_eq!(line(&json!("a\u{202e}b\n\t c\u{7}"), 80), "a b c");
        assert_eq!(line(&json!("São Paulo RP"), 5), "São…");
        assert_eq!(line(&json!(5), 80), "");
    }

    #[test]
    fn busy_servers_first_and_odd_entries_left_out() {
        let list = listed(&json!([
            {"server_id": id('1'), "name": "Private", "players": 0, "max_players": 32, "whitelisted": true},
            {"server_id": id('2'), "name": "Zed", "players": 0, "max_players": 64},
            {"server_id": id('3'), "name": "Busy", "players": 9, "max_players": 64, "tags": ["rp", 5, ""], "description": "Hi"},
            {"server_id": id('3'), "name": "Same id again"},
            {"server_id": id('4'), "name": " "},
            {"server_id": "cta:nope", "name": "Bad id"},
            {"server_id": id('5'), "name": "alpha", "players": -4, "max_players": "x", "tags": "rp"},
            null, 7
        ]));
        assert_eq!(list.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Busy", "alpha", "Zed", "Private"]);
        assert_eq!(list[0], Server { id: id('3'), name: "Busy".into(), about: "Hi".into(), tags: vec!["rp".into()], players: 9, max: 64, whitelist: false });
        assert_eq!((list[1].players, list[1].max, list[1].tags.len()), (0, 0, 0));
        assert!(listed(&json!({"error": 1})).is_empty());
    }

    #[test]
    fn the_program_is_read_from_the_link_command() {
        assert_eq!(command_exe(r#""C:\My games\AmericasM.exe" --connect-uri "%1""#), Some(r"C:\My games\AmericasM.exe"));
        assert_eq!(command_exe("AmericasM.exe %1"), None);
        assert_eq!(command_exe("\"\""), None);
    }
}
