//! Simulation-step cap for vodka and larp, applied in the game process the launcher
//! started. The title clamps one step to 1/15 s, so under 15 fps the world falls behind
//! real time. Raising that cap (70–250 ms) lets the world catch up. The frame rate is
//! left alone. The value lives only in that process and is gone when the process exits.
//!
//! The image size and the three timing sites are the checks from the simulation patch
//! for the Xbox Series 1.0.2.1 image. If they do not match, nothing is written.

use serde::Serialize;

const IMAGE_SIZE: u32 = 0x0B06_D000;
const CAP_OFFSET: u64 = 0x0615_9EC0;
const STOCK_CAP: f32 = 0.0666666701;
const SITE1: u64 = 0x01E0_FC62;
const SITE2: u64 = 0x0224_359A;
const SITE3: u64 = 0x0224_1FDB;

#[derive(Serialize)]
pub struct SimStatus {
    pub running: bool,
    /// The cap read from the game, in milliseconds, when the image was found.
    pub current_ms: Option<f64>,
    pub message: String,
}

/// vodka.exe and larp*.exe. Other builds do not get this setting.
pub(crate) fn vodka_or_larp(exe: &str) -> bool {
    let name = std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    name == "vodka" || name.starts_with("larp")
}

pub(crate) fn clamp_ms(ms: u16) -> u16 {
    ms.clamp(70, 250)
}

fn cap_seconds(ms: u16) -> f32 {
    clamp_ms(ms) as f32 / 1000.0
}

/// Applies or restores the cap on the process tree of `root`, and reports what it read.
/// `written` is the value this launcher last stored, so turning the setting off puts
/// the stock cap back and does not touch a game this launcher never changed.
pub(crate) fn sync(root: u32, on: bool, cap_ms: u16, written: &mut Option<f32>) -> (String, Option<f64>) {
    #[cfg(windows)]
    {
        sync_win(root, on, cap_ms, written)
    }
    #[cfg(not(windows))]
    {
        let _ = (root, on, cap_ms, written);
        ("The simulation patch runs on Windows.".into(), None)
    }
}

#[tauri::command]
pub fn sim_status(id: String, state: tauri::State<crate::AppState>) -> Result<SimStatus, String> {
    if !crate::install::valid_id(&id) {
        return Err("not a build".into());
    }
    let inst = crate::install::load(&id).ok_or("not installed")?;
    if !vodka_or_larp(&inst.exe) {
        return Ok(SimStatus { running: false, current_ms: None, message: "This build does not use the simulation patch.".into() });
    }
    let pid = {
        let guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().filter(|r| r.id == id).map(|r| r.child.id())
    };
    let Some(pid) = pid else {
        let message = if inst.prefs.sim_patch {
            format!("On. The {} ms cap is applied once the game image is loaded.", clamp_ms(inst.prefs.sim_cap_ms))
        } else {
            "Off. The game keeps its 66.67 ms cap.".into()
        };
        return Ok(SimStatus { running: false, current_ms: None, message });
    };
    let mut written = {
        let guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().and_then(|r| r.sim_written)
    };
    let (message, current_ms) = sync(pid, inst.prefs.sim_patch, inst.prefs.sim_cap_ms, &mut written);
    if let Some(run) = state.run.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        if run.id == id {
            run.sim_written = written;
        }
    }
    Ok(SimStatus { running: true, current_ms, message })
}

#[cfg(windows)]
fn sync_win(root: u32, on: bool, cap_ms: u16, written: &mut Option<f32>) -> (String, Option<f64>) {
    let Some(module) = find_title(root) else {
        return ("Waiting for the game image. It appears once the title is running.".into(), None);
    };
    let handle = match open_target(module.pid) {
        Some(h) => h,
        None => return ("Could not open the game process.".into(), None),
    };
    let result = (|| {
        let cap = read_f32(handle, module.base + CAP_OFFSET)?;
        let site1 = read_bytes(handle, module.base + SITE1, 6)?;
        let site2 = read_bytes(handle, module.base + SITE2, 6)?;
        let site3 = read_bytes(handle, module.base + SITE3, 7)?;
        if !rate_site1(&site1) || !rate_site2(&site2) || !rate_site3(&site3) {
            return Err("This game image is not the 1.0.2.1 build the patch knows. Nothing was written.".into());
        }
        if !cap.is_finite() || !(0.03..=1.0).contains(&cap) {
            return Err("The simulation cap is outside the expected range. Nothing was written.".into());
        }
        let current_ms = (cap as f64) * 1000.0;
        if on {
            let want = cap_seconds(cap_ms);
            if (cap - want).abs() < 0.00005 {
                *written = Some(want);
                return Ok((format!("Applied. The simulation step cap is {} ms.", clamp_ms(cap_ms)), Some(current_ms)));
            }
            write_f32(handle, module.base + CAP_OFFSET, want)?;
            *written = Some(want);
            Ok((format!("Applied a {} ms simulation step cap. The frame rate was left alone.", clamp_ms(cap_ms)), Some(clamp_ms(cap_ms) as f64)))
        } else if written.is_some() {
            write_f32(handle, module.base + CAP_OFFSET, STOCK_CAP)?;
            *written = None;
            Ok(("Restored the game's 66.67 ms cap.".into(), Some(66.67)))
        } else {
            Ok((format!("Off. The game's cap is {:.2} ms.", current_ms), Some(current_ms)))
        }
    })();
    unsafe { windows_sys::Win32::Foundation::CloseHandle(handle) };
    match result {
        Ok(v) => v,
        Err(message) => (message, None),
    }
}

#[cfg(windows)]
pub(crate) struct TitleModule {
    pub pid: u32,
    pub base: u64,
}

#[cfg(windows)]
pub(crate) fn find_title(root: u32) -> Option<TitleModule> {
    use std::collections::HashSet;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    };
    if root == 0 {
        return None;
    }
    let mut family = HashSet::new();
    family.insert(root);
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap.is_null() || snap == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut edges = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..PROCESSENTRY32W::default() };
    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            edges.push((entry.th32ProcessID, entry.th32ParentProcessID));
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe { CloseHandle(snap) };
    loop {
        let before = family.len();
        for (pid, parent) in &edges {
            if family.contains(parent) {
                family.insert(*pid);
            }
        }
        if family.len() == before {
            break;
        }
    }
    for pid in family {
        if let Some(base) = module_base(pid) {
            return Some(TitleModule { pid, base });
        }
    }
    None
}

#[cfg(windows)]
fn module_base(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, MODULEENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32};
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32, pid) };
    if snap.is_null() || snap == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut entry = MODULEENTRY32W { dwSize: std::mem::size_of::<MODULEENTRY32W>() as u32, ..MODULEENTRY32W::default() };
    let mut found = None;
    if unsafe { Module32FirstW(snap, &mut entry) } != 0 {
        loop {
            let name = wide(&entry.szModule);
            if known_module(&name) && entry.modBaseSize == IMAGE_SIZE {
                found = Some(entry.modBaseAddr as u64);
                break;
            }
            entry.dwSize = std::mem::size_of::<MODULEENTRY32W>() as u32;
            if unsafe { Module32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe { CloseHandle(snap) };
    found
}

fn known_module(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "game_scarlett_master.exe"
        || (lower.starts_with("victory-image-") && lower.ends_with(".dll"))
        || (lower.starts_with("vodka-image-") && lower.ends_with(".dll"))
        || (lower.starts_with("larp-image-") && lower.ends_with(".dll"))
}

#[cfg(windows)]
fn wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[cfg(windows)]
pub(crate) fn open_target(pid: u32) -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE};
    let access = PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE | PROCESS_QUERY_INFORMATION;
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() { None } else { Some(handle) }
}

#[cfg(windows)]
pub(crate) fn read_bytes(process: windows_sys::Win32::Foundation::HANDLE, address: u64, len: usize) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    let mut buf = vec![0u8; len];
    let mut read = 0usize;
    let ok = unsafe { ReadProcessMemory(process, address as *const _, buf.as_mut_ptr().cast(), len, &mut read) };
    if ok == 0 || read != len {
        return Err("Could not read the game process.".into());
    }
    Ok(buf)
}

#[cfg(windows)]
fn read_f32(process: windows_sys::Win32::Foundation::HANDLE, address: u64) -> Result<f32, String> {
    let buf = read_bytes(process, address, 4)?;
    Ok(f32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]))
}

#[cfg(windows)]
fn write_f32(process: windows_sys::Win32::Foundation::HANDLE, address: u64, value: f32) -> Result<(), String> {
    use windows_sys::Win32::System::Diagnostics::Debug::{ReadProcessMemory, WriteProcessMemory};
    use windows_sys::Win32::System::Memory::{VirtualProtectEx, PAGE_EXECUTE_READWRITE};
    let data = value.to_le_bytes();
    let location = address as *const _;
    let mut old = 0u32;
    let protected = unsafe { VirtualProtectEx(process, location, data.len(), PAGE_EXECUTE_READWRITE, &mut old) };
    if protected == 0 {
        return Err("Could not change memory protection. Nothing was written.".into());
    }
    let mut original = [0u8; 4];
    let mut got = 0usize;
    let _ = unsafe { ReadProcessMemory(process, location, original.as_mut_ptr().cast(), 4, &mut got) };
    let mut wrote = 0usize;
    let ok = unsafe { WriteProcessMemory(process, location, data.as_ptr().cast(), data.len(), &mut wrote) };
    if ok == 0 || wrote != data.len() {
        let mut ignored = 0usize;
        let _ = unsafe { WriteProcessMemory(process, location, original.as_ptr().cast(), original.len(), &mut ignored) };
        let mut ignored_prot = 0u32;
        unsafe { VirtualProtectEx(process, location, data.len(), old, &mut ignored_prot) };
        return Err("The write did not finish. The previous value was put back.".into());
    }
    let check = read_f32(process, address)?;
    if (check - value).abs() * 1000.0 > 0.05 {
        let mut ignored = 0usize;
        let _ = unsafe { WriteProcessMemory(process, location, original.as_ptr().cast(), original.len(), &mut ignored) };
        let mut ignored_prot = 0u32;
        unsafe { VirtualProtectEx(process, location, data.len(), old, &mut ignored_prot) };
        return Err("The value did not read back. The previous value was put back.".into());
    }
    let mut ignored_prot = 0u32;
    unsafe { VirtualProtectEx(process, location, data.len(), old, &mut ignored_prot) };
    Ok(())
}

/// Writes `data` and reads it back. On a mismatch the previous bytes are put back.
#[cfg(windows)]
pub(crate) fn write_bytes(process: windows_sys::Win32::Foundation::HANDLE, address: u64, data: &[u8]) -> Result<(), String> {
    use windows_sys::Win32::System::Diagnostics::Debug::{FlushInstructionCache, ReadProcessMemory, WriteProcessMemory};
    use windows_sys::Win32::System::Memory::{VirtualProtectEx, PAGE_EXECUTE_READWRITE};
    let location = address as *const _;
    let mut old = 0u32;
    let protected = unsafe { VirtualProtectEx(process, location, data.len(), PAGE_EXECUTE_READWRITE, &mut old) };
    if protected == 0 {
        return Err("Could not change memory protection. Nothing was written.".into());
    }
    let mut original = vec![0u8; data.len()];
    let mut got = 0usize;
    let _ = unsafe { ReadProcessMemory(process, location, original.as_mut_ptr().cast(), original.len(), &mut got) };
    let mut wrote = 0usize;
    let ok = unsafe { WriteProcessMemory(process, location, data.as_ptr().cast(), data.len(), &mut wrote) };
    if ok == 0 || wrote != data.len() {
        let mut ignored = 0usize;
        let _ = unsafe { WriteProcessMemory(process, location, original.as_ptr().cast(), original.len(), &mut ignored) };
        let mut ignored_prot = 0u32;
        unsafe { VirtualProtectEx(process, location, data.len(), old, &mut ignored_prot) };
        return Err("The write did not finish. The previous bytes were put back.".into());
    }
    let check = read_bytes(process, address, data.len())?;
    if check != data {
        let mut ignored = 0usize;
        let _ = unsafe { WriteProcessMemory(process, location, original.as_ptr().cast(), original.len(), &mut ignored) };
        let mut ignored_prot = 0u32;
        unsafe { VirtualProtectEx(process, location, data.len(), old, &mut ignored_prot) };
        return Err("The bytes did not read back. The previous bytes were put back.".into());
    }
    unsafe { FlushInstructionCache(process, location, data.len()) };
    let mut ignored_prot = 0u32;
    unsafe { VirtualProtectEx(process, location, data.len(), old, &mut ignored_prot) };
    Ok(())
}

fn rate_site1(bytes: &[u8]) -> bool {
    if bytes.len() < 6 {
        return false;
    }
    if bytes[0] == 0x8B && bytes[1] == 0x87 && bytes[2] == 0x10 && bytes[3] == 0x02 && bytes[4] == 0x00 && bytes[5] == 0x00 {
        return true;
    }
    if bytes[0] == 0xB8 && bytes[5] == 0x90 {
        let rate = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
        return (1..=240).contains(&rate);
    }
    false
}

fn rate_site2(bytes: &[u8]) -> bool {
    if bytes.len() < 6 {
        return false;
    }
    if bytes[0] == 0x8B && bytes[1] == 0x86 && bytes[2] == 0x10 && bytes[3] == 0x02 && bytes[4] == 0x00 && bytes[5] == 0x00 {
        return true;
    }
    if bytes[0] == 0xB8 && bytes[5] == 0x90 {
        let rate = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
        return (1..=240).contains(&rate);
    }
    false
}

fn rate_site3(bytes: &[u8]) -> bool {
    if bytes.len() < 7 {
        return false;
    }
    if bytes[0] == 0x83 && bytes[1] == 0xB8 && bytes[2] == 0x10 && bytes[3] == 0x02 && bytes[4] == 0x00 && bytes[5] == 0x00 {
        return true;
    }
    if bytes[0] == 0xB8 && bytes[5] == 0xEB && bytes[6] == 0x0D {
        let rate = u32::from_le_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
        return (1..=240).contains(&rate);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timing_sites_match_the_known_patterns_only() {
        assert!(rate_site1(&[0x8B, 0x87, 0x10, 0x02, 0x00, 0x00]));
        assert!(rate_site1(&[0xB8, 60, 0, 0, 0, 0x90]));
        assert!(!rate_site1(&[0x90, 0x90, 0x90, 0x90, 0x90, 0x90]));
        assert!(rate_site2(&[0x8B, 0x86, 0x10, 0x02, 0x00, 0x00]));
        assert!(!rate_site2(&[0xB8, 0, 0, 0, 0, 0x90]));
        assert!(rate_site3(&[0x83, 0xB8, 0x10, 0x02, 0x00, 0x00, 0x00]));
        assert!(rate_site3(&[0xB8, 30, 0, 0, 0, 0xEB, 0x0D]));
        assert!(!rate_site3(&[0xB8, 30, 0, 0, 0, 0x90, 0x90]));
    }

    #[test]
    fn only_vodka_and_larp_and_the_cap_stays_in_range() {
        assert!(vodka_or_larp(r"vodka.exe"));
        assert!(vodka_or_larp(r"bin\larp.exe"));
        assert!(!vodka_or_larp(r"revive.exe"));
        assert!(!vodka_or_larp(r"victory-amd.exe"));
        assert_eq!(clamp_ms(10), 70);
        assert_eq!(clamp_ms(150), 150);
        assert_eq!(clamp_ms(900), 250);
        assert!(known_module("vodka-image-123.dll"));
        assert!(known_module("game_scarlett_master.exe"));
        assert!(!known_module("vodka.exe"));
    }
}
