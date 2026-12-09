//! The window's backdrop. On Windows 11 the system draws Mica (the frosted, wallpaper-tinted
//! material of its own apps) under the page; the page then leaves its chrome see-through. On
//! Windows 10 there is no Mica and the page paints its own dark backdrop. Mica is drawn by the
//! desktop compositor, so it costs the game nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::window::{Effect, EffectsBuilder};
use tauri::Manager;

static MICA: AtomicBool = AtomicBool::new(false);

/// Whether the window has Mica under it.
pub fn mica() -> bool {
    MICA.load(Ordering::Relaxed)
}

pub fn apply(app: &tauri::App) {
    let Some(win) = app.get_webview_window("main") else { return };
    if windows_build() >= 22000 && win.set_effects(EffectsBuilder::new().effect(Effect::MicaDark).build()).is_ok() {
        MICA.store(true, Ordering::Relaxed);
    }
}

/// The Windows build number (22000 and up is Windows 11), from the registry.
#[cfg(windows)]
fn windows_build() -> u32 {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let key = wide(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let name = wide("CurrentBuildNumber");
    let mut buf = [0u16; 32];
    let mut size = std::mem::size_of_val(&buf) as u32;
    // SAFETY: the key and name are NUL-terminated, and `size` is the buffer's size in bytes.
    let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
    if rc != 0 {
        return 0;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len]).trim().parse().unwrap_or(0)
}

#[cfg(not(windows))]
fn windows_build() -> u32 {
    0
}
