//! CPU, memory and the card, for the graphs beside the console log.
//! RAM is what Windows reports in use. VRAM is the card's dedicated memory
//! in use, the counter Task Manager shows. The GPU figure is the busiest
//! card's 3D engines. Nothing is drawn on the game.

use serde::Serialize;
use std::sync::Mutex;

#[derive(Serialize, Clone)]
pub struct PcMeters {
    pub cpu: Option<f64>,
    pub ram_used: u64,
    pub ram_total: u64,
    pub gpu: Option<f64>,
    pub vram_used: Option<u64>,
    pub vram_total: Option<u64>,
}

#[tauri::command]
pub async fn pc_meters() -> PcMeters {
    tauri::async_runtime::spawn_blocking(|| {
        let (ram_used, ram_total) = ram();
        PcMeters { cpu: cpu_used(), ram_used, ram_total, gpu: gpu_used(), vram_used: vram_used(), vram_total: vram_total() }
    })
    .await
    .unwrap_or(PcMeters { cpu: None, ram_used: 0, ram_total: 0, gpu: None, vram_used: None, vram_total: None })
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
