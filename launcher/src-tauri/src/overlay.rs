//! A small window on top of the game. It is click-through, so the game still gets the mouse.
//! The frame rate is the one the build writes on its own window title (the same reading a
//! session keeps). RAM is what Windows reports in use. VRAM is the card's dedicated memory
//! in use, the counter Task Manager shows. Nothing is estimated.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::play;
use crate::AppState;

#[derive(Serialize, Deserialize, Clone)]
pub struct OverlayCfg {
    #[serde(default)]
    pub on: bool,
    /// "tl", "tr", "bl" or "br": which corner of the game window.
    #[serde(default = "corner")]
    pub corner: String,
    #[serde(default = "yes")]
    pub fps: bool,
    #[serde(default)]
    pub avg: bool,
    #[serde(default)]
    pub low1: bool,
    #[serde(default)]
    pub frame: bool,
    #[serde(default)]
    pub draws: bool,
    #[serde(default = "yes")]
    pub ram: bool,
    #[serde(default = "yes")]
    pub vram: bool,
    /// The running build's own working set.
    #[serde(default)]
    pub game_ram: bool,
    #[serde(default)]
    pub cpu: bool,
    /// The busiest 3D engine, the counter Task Manager shows as 3D.
    #[serde(default)]
    pub gpu: bool,
    /// "compact", "bars" or "graph".
    #[serde(default = "compact")]
    pub style: String,
    /// "white", "green", "amber" or "cyan".
    #[serde(default = "white")]
    pub color: String,
}

fn corner() -> String {
    "tl".into()
}
fn yes() -> bool {
    true
}
fn compact() -> String {
    "compact".into()
}
fn white() -> String {
    "white".into()
}
pub fn known_style(name: &str) -> bool {
    matches!(name, "compact" | "bars" | "graph")
}
pub fn known_color(name: &str) -> bool {
    matches!(name, "white" | "green" | "amber" | "cyan")
}

impl Default for OverlayCfg {
    fn default() -> Self {
        OverlayCfg {
            on: false,
            corner: corner(),
            fps: true,
            avg: false,
            low1: false,
            frame: false,
            draws: false,
            ram: true,
            vram: true,
            game_ram: false,
            cpu: false,
            gpu: false,
            style: compact(),
            color: white(),
        }
    }
}

pub fn known_corner(name: &str) -> bool {
    matches!(name, "tl" | "tr" | "bl" | "br")
}

#[derive(Serialize)]
pub struct OverlayView {
    fps: Option<f64>,
    avg: Option<f64>,
    low1: Option<f64>,
    /// The build's own "ms/frame" when the title has it, otherwise 1000 / the rate.
    frame_ms: Option<f64>,
    draws: Option<f64>,
    ram_used: u64,
    ram_total: u64,
    vram_used: Option<u64>,
    vram_total: Option<u64>,
    game_ram: Option<u64>,
    cpu: Option<f64>,
    corner: String,
    show_fps: bool,
    show_avg: bool,
    show_low1: bool,
    show_frame: bool,
    show_draws: bool,
    show_ram: bool,
    show_vram: bool,
    show_game_ram: bool,
    show_cpu: bool,
    gpu: Option<f64>,
    show_gpu: bool,
    style: String,
    color: String,
}

/// Opens the overlay while a build runs and the switch is on, and hides it otherwise.
/// Window creation has to happen on the main thread, and a game can start on another.
pub fn sync(app: &AppHandle) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || open(&app));
}

fn open(app: &AppHandle) {
    if STOP.load(Ordering::Relaxed) {
        return;
    }
    let want = play::config().overlay.on && play::running_id(&app.state::<AppState>()).is_some();
    if !want {
        if let Some(window) = app.get_webview_window("overlay") {
            let _ = window.hide();
        }
        return;
    }
    if app.get_webview_window("overlay").is_none() {
        // Hidden, and off the launcher, until `place` has the game's own window.
        let _ = WebviewWindowBuilder::new(app, "overlay", WebviewUrl::App("overlay.html".into()))
            .title("Overlay")
            .inner_size(220.0, 120.0)
            .position(-32000.0, -32000.0)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .shadow(false)
            .focused(false)
            .visible(false)
            .background_color(tauri::window::Color(0, 0, 0, 0))
            .build();
        if let Some(window) = app.get_webview_window("overlay") {
            let _ = window.set_focusable(false);
            let _ = window.set_ignore_cursor_events(true);
        }
    }
    follow(app.clone());
    place(app);
}

/// Moves the overlay on the main thread. Window calls from the sample thread are what took
/// the launcher down, and a window shown before the game is found sits on the launcher.
static STOP: AtomicBool = AtomicBool::new(false);

/// The overlay window and its follow thread keep the process alive after the main window
/// closes. Both have to stop first.
pub fn shutdown(app: &AppHandle) {
    STOP.store(true, Ordering::Relaxed);
    let Some(window) = app.get_webview_window("overlay") else { return };
    // Drop the game as owner first. An owned window stayed up, and the process with it.
    if let Ok(raw) = window.hwnd() {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, ShowWindow, GWLP_HWNDPARENT};
        let hwnd = raw.0 as HWND;
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, 0);
            ShowWindow(hwnd, 0);
        }
    }
    let _ = window.hide();
    let _ = window.destroy();
}

fn follow(app: AppHandle) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        loop {
            for _ in 0..5 {
                if STOP.load(Ordering::Relaxed) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            if STOP.load(Ordering::Relaxed) {
                return;
            }
            let app = app.clone();
            // Do not wait on the main thread once shutdown has started: that wait is what
            // left the process in Task Manager.
            if app.clone().run_on_main_thread(move || {
                if !STOP.load(Ordering::Relaxed) {
                    place(&app);
                }
            }).is_err() {
                return;
            }
        }
    });
}

fn place(app: &AppHandle) {
    if STOP.load(Ordering::Relaxed) {
        return;
    }
    let Some(window) = app.get_webview_window("overlay") else { return };
    let cfg = play::config().overlay;
    let found = {
        let state = app.state::<AppState>();
        let guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
        guard.as_ref().filter(|_| cfg.on).map(|run| (run.app_dir.clone(), run.child.id()))
    };
    let Some((root, pid)) = found else {
        let _ = window.hide();
        return;
    };
    let Some(game) = crate::fps::game_box(&root, pid) else {
        conceal(&window);
        return;
    };
    if !crate::fps::game_in_front(pid, game.pid) {
        conceal(&window);
        return;
    }
    stick(&window, &game, &cfg);
}

fn conceal(window: &tauri::WebviewWindow) {
    let _ = window.hide();
    if let Ok(raw) = window.hwnd() {
        // SAFETY: the overlay's own window. SW_HIDE is 0.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(raw.0 as windows_sys::Win32::Foundation::HWND, 0) };
    }
}

fn stick(window: &tauri::WebviewWindow, game: &crate::fps::GameBox, cfg: &OverlayCfg) {
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_SHOWWINDOW};
    let Ok(raw) = window.hwnd() else { return };
    let overlay = raw.0 as HWND;
    // A short line of numbers, the same corner counter Vodka draws. Not a panel owned by the game.
    let width = 220i32;
    let height = if cfg.style == "graph" { 160 } else { 120 };
    let pad = 8i32;
    let (x, y) = match cfg.corner.as_str() {
        "tr" => (game.right - width - pad, game.top + pad),
        "bl" => (game.left + pad, game.bottom - height - pad),
        "br" => (game.right - width - pad, game.bottom - height - pad),
        _ => (game.left + pad, game.top + pad),
    };
    // SAFETY: the overlay's own window. It is topmost and does not take focus. It is not owned
    // by the game, so closing the launcher can destroy it.
    unsafe {
        SetWindowPos(overlay, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

#[tauri::command]
pub async fn overlay_sample(app: AppHandle) -> Option<OverlayView> {
    tauri::async_runtime::spawn_blocking(move || read(&app)).await.ok().flatten()
}

fn read(app: &AppHandle) -> Option<OverlayView> {
    let cfg = play::config().overlay;
    if !cfg.on {
        return None;
    }
    let (app_dir, game_log, log, exe, id, started, pid) = {
        let state = app.state::<AppState>();
        let guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
        let run = guard.as_ref()?;
        (run.app_dir.clone(), run.game_log.clone(), run.log.clone(), run.exe.clone(), run.id.clone(), run.started, run.child.id())
    };
    let found = crate::fps::game_box(&app_dir, pid);
    let title = found.as_ref().map(|f| f.title.clone()).unwrap_or_default();
    let parsed = crate::fps::frame_on_line(&title);
    let fps = parsed.map(|p| p.0).or_else(crate::fps::live);
    let draws = parsed.and_then(|p| p.1);
    let frame_ms = crate::fps::reported_frame_ms(&title).or_else(|| fps.map(|v| 1000.0 / v));
    let (avg, low1) = if cfg.avg || cfg.low1 {
        let ended = crate::install::now();
        let logs = crate::fps::session_logs(&app_dir, &[&game_log, &log], &exe, &id, started, ended);
        let window = {
            let state = app.state::<AppState>();
            let guard = state.run.lock().unwrap_or_else(|e| e.into_inner());
            guard.as_ref().and_then(|r| r.watch.as_ref().map(|w| w.peek())).unwrap_or_default()
        };
        let stats = crate::fps::session_stats(&logs, started, ended, &window);
        (stats.avg, stats.low1)
    } else {
        (None, None)
    };
    let (ram_used, ram_total) = ram();
    Some(OverlayView {
        fps,
        avg,
        low1,
        frame_ms,
        draws,
        ram_used,
        ram_total,
        vram_used: vram_used(),
        vram_total: vram_total(),
        game_ram: found.as_ref().and_then(|f| working_set(f.pid)),
        cpu: cpu_used(),
        gpu: if cfg.gpu { gpu_used() } else { None },
        corner: if known_corner(&cfg.corner) { cfg.corner } else { corner() },
        show_fps: cfg.fps,
        show_avg: cfg.avg,
        show_low1: cfg.low1,
        show_frame: cfg.frame,
        show_draws: cfg.draws,
        show_ram: cfg.ram,
        show_vram: cfg.vram,
        show_game_ram: cfg.game_ram,
        show_cpu: cfg.cpu,
        show_gpu: cfg.gpu,
        style: if known_style(&cfg.style) { cfg.style } else { compact() },
        color: if known_color(&cfg.color) { cfg.color } else { white() },
    })
}

fn ram() -> (u64, u64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut info = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..MEMORYSTATUSEX::default() };
    // SAFETY: `dwLength` is the struct size, which is what the call requires.
    if unsafe { GlobalMemoryStatusEx(&mut info) } == 0 {
        return (0, 0);
    }
    (info.ullTotalPhys.saturating_sub(info.ullAvailPhys), info.ullTotalPhys)
}

fn working_set(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ};
    // SAFETY: the process id of the game's window. The handle is closed below.
    let h = unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid) };
    if h.is_null() {
        return None;
    }
    let mut c = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..PROCESS_MEMORY_COUNTERS::default() };
    // SAFETY: the handle opened above and a struct of `cb` bytes.
    let ok = unsafe { K32GetProcessMemoryInfo(h, &mut c, c.cb) } != 0;
    unsafe { CloseHandle(h) };
    ok.then_some(c.WorkingSetSize as u64)
}

fn cpu_used() -> Option<f64> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    fn ticks(f: FILETIME) -> u64 {
        ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
    }
    let mut idle = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut kernel = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut user = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    // SAFETY: three FILETIME outs.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let idle = ticks(idle);
    let total = ticks(kernel).saturating_add(ticks(user));
    static LAST: Mutex<Option<(u64, u64)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let pct = last.and_then(|(pi, pt)| {
        let di = idle.saturating_sub(pi);
        let dt = total.saturating_sub(pt);
        (dt > 0).then(|| (1.0 - di as f64 / dt as f64) * 100.0).map(|v| v.clamp(0.0, 100.0))
    });
    *last = Some((idle, total));
    pct
}

struct VramQuery {
    query: usize,
    counter: usize,
}

fn vram_query() -> Option<VramQuery> {
    use windows_sys::Win32::System::Performance::{PdhAddEnglishCounterW, PdhOpenQueryW};
    static QUERY: Mutex<Option<VramQuery>> = Mutex::new(None);
    let mut slot = QUERY.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_some() {
        return slot.clone_query();
    }
    let mut query = std::ptr::null_mut();
    // SAFETY: an out pointer for a new query.
    if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 || query.is_null() {
        return None;
    }
    let path: Vec<u16> = "\\GPU Adapter Memory(*)\\Dedicated Usage".encode_utf16().chain(Some(0)).collect();
    let mut counter = std::ptr::null_mut();
    // SAFETY: the query opened above and a NUL-terminated English counter path.
    if unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) } != 0 || counter.is_null() {
        return None;
    }
    // One collection now, so the next read already has a sample. This gauge does not need a rate.
    unsafe { windows_sys::Win32::System::Performance::PdhCollectQueryData(query) };
    *slot = Some(VramQuery { query: query as usize, counter: counter as usize });
    slot.clone_query()
}

trait CloneQuery {
    fn clone_query(&self) -> Option<VramQuery>;
}
impl CloneQuery for Option<VramQuery> {
    fn clone_query(&self) -> Option<VramQuery> {
        self.as_ref().map(|q| VramQuery { query: q.query, counter: q.counter })
    }
}

fn vram_used() -> Option<u64> {
    use windows_sys::Win32::System::Performance::{PdhCollectQueryData, PdhGetFormattedCounterArrayW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_LARGE, PDH_MORE_DATA};
    let q = vram_query()?;
    let query = q.query as *mut std::ffi::c_void;
    let counter = q.counter as *mut std::ffi::c_void;
    // The first collection has no sample yet. A second one, a moment later, does.
    // SAFETY: the query opened in `vram_query`.
    let _ = unsafe { PdhCollectQueryData(query) };
    let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); 16];
    let mut size = (items.len() * std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) as u32;
    let mut count = 0u32;
    // SAFETY: `items` is the buffer. A null buffer here has crashed the process, so this always passes one.
    let mut rc = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, items.as_mut_ptr()) };
    if rc == PDH_MORE_DATA {
        let n = (size as usize / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()).clamp(1, 64);
        items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); n];
        size = (items.len() * std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) as u32;
        rc = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_LARGE, &mut size, &mut count, items.as_mut_ptr()) };
    }
    if rc != 0 {
        return None;
    }
    let best = items.iter().take(count as usize).filter_map(|item| {
        let status = item.FmtValue.CStatus;
        if status != 0 && status != 1 {
            return None;
        }
        // "_Total" is the sum of the adapters. The busiest card is the one in use.
        if !item.szName.is_null() {
            let mut len = 0usize;
            while len < 260 && unsafe { *item.szName.add(len) } != 0 {
                len += 1;
            }
            let name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(item.szName, len) });
            if name.eq_ignore_ascii_case("_Total") {
                return None;
            }
        }
        let bytes = unsafe { item.FmtValue.Anonymous.largeValue };
        (bytes > 0).then_some(bytes as u64)
    }).max();
    best
}

/// Busiest adapter's 3D engines added together, then clamped to 100. That is the 3D figure
/// Task Manager shows. Other engines (copy, video) are left out so they are not counted twice.
fn gpu_used() -> Option<f64> {
    use std::collections::HashMap;
    use windows_sys::Win32::System::Performance::{PdhAddEnglishCounterW, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA};
    struct Query { query: usize, counter: usize }
    static SLOT: Mutex<Option<Query>> = Mutex::new(None);
    let mut slot = SLOT.lock().unwrap_or_else(|e| e.into_inner());
    if slot.is_none() {
        let mut query = std::ptr::null_mut();
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 || query.is_null() {
            return None;
        }
        let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage".encode_utf16().chain(Some(0)).collect();
        let mut counter = std::ptr::null_mut();
        if unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) } != 0 || counter.is_null() {
            return None;
        }
        unsafe { PdhCollectQueryData(query) };
        *slot = Some(Query { query: query as usize, counter: counter as usize });
    }
    let Some(q) = slot.as_ref() else { return None };
    let query = q.query as *mut std::ffi::c_void;
    let counter = q.counter as *mut std::ffi::c_void;
    drop(slot);
    unsafe { PdhCollectQueryData(query) };
    let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); 64];
    let mut size = (items.len() * std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) as u32;
    let mut count = 0u32;
    let mut rc = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, items.as_mut_ptr()) };
    if rc == PDH_MORE_DATA {
        let n = (size as usize / std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()).clamp(1, 256);
        items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); n];
        size = (items.len() * std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()) as u32;
        rc = unsafe { PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, items.as_mut_ptr()) };
    }
    if rc != 0 {
        return None;
    }
    let mut by_card: HashMap<String, f64> = HashMap::new();
    for item in items.iter().take(count as usize) {
        if item.FmtValue.CStatus != 0 && item.FmtValue.CStatus != 1 || item.szName.is_null() {
            continue;
        }
        let mut len = 0usize;
        while len < 260 && unsafe { *item.szName.add(len) } != 0 {
            len += 1;
        }
        let name = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(item.szName, len) });
        if !name.contains("engtype_3D") {
            continue;
        }
        let card = name.find("luid_").map(|i| name[i..].split("_eng_").next().unwrap_or("").to_owned()).unwrap_or_default();
        let value = unsafe { item.FmtValue.Anonymous.doubleValue };
        if value.is_finite() && value > 0.0 {
            *by_card.entry(card).or_insert(0.0) += value;
        }
    }
    by_card.into_values().reduce(f64::max).map(|v| v.clamp(0.0, 100.0))
}

fn vram_total() -> Option<u64> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_QWORD};
    static CACHE: Mutex<Option<u64>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = *cache {
        return (v > 0).then_some(v);
    }
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let mut best = 0u64;
    for i in 0..16 {
        let key = wide(&format!(r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"));
        let name = wide("HardwareInformation.qwMemorySize");
        let mut qword = 0u64;
        let mut size = std::mem::size_of::<u64>() as u32;
        // SAFETY: NUL-terminated key and name, and a buffer of `size` bytes.
        let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_QWORD, std::ptr::null_mut(), &mut qword as *mut u64 as *mut _, &mut size) };
        if rc == 0 && qword > best {
            best = qword;
            continue;
        }
        let mut bytes = [0u8; 8];
        size = 8;
        let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), bytes.as_mut_ptr().cast(), &mut size) };
        if rc == 0 && size >= 8 {
            let v = u64::from_le_bytes(bytes);
            if v > best {
                best = v;
            }
            continue;
        }
        let alt = wide("HardwareInformation.MemorySize");
        let mut dword = 0u32;
        size = 4;
        let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), alt.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), &mut dword as *mut u32 as *mut _, &mut size) };
        if rc == 0 && dword as u64 > best {
            best = dword as u64;
        }
    }
    *cache = Some(best);
    (best > 0).then_some(best)
}
