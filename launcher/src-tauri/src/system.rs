//! Your PC: graphics card, video memory, RAM, commit limit, processor and
//! Windows, asked once through PowerShell (no window), and checked against what
//! the builds need. Nothing leaves the PC.

use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

use serde::Serialize;

const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$cards = @()
Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*' |
  ForEach-Object {
    $mem = $_.'HardwareInformation.qwMemorySize'
    if (-not $mem) { $mem = $_.'HardwareInformation.MemorySize' }
    if ($mem -is [byte[]]) { $mem = [BitConverter]::ToUInt32($mem, 0) }
    if ($_.DriverDesc) { $cards += [pscustomobject]@{ name = $_.DriverDesc; vram = [double]$mem; driver = $_.DriverVersion; date = [string]$_.DriverDate } }
  }
$cs = Get-CimInstance Win32_ComputerSystem
$os = Get-CimInstance Win32_OperatingSystem
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
[pscustomobject]@{
  cards = $cards
  ram = [double]$cs.TotalPhysicalMemory
  commit = [double]$os.TotalVirtualMemorySize * 1024
  os = $os.Caption
  build = $os.BuildNumber
  cpu = $cpu.Name
  cores = $cpu.NumberOfCores
  threads = $cpu.NumberOfLogicalProcessors
} | ConvertTo-Json -Depth 4 -Compress
"#;

#[derive(Serialize, Default)]
pub struct Check {
    /// "ok", "warn" or "bad".
    level: String,
    title: String,
    value: String,
    note: String,
}

#[derive(Serialize, Default)]
pub struct System {
    pub(crate) gpu: String,
    pub(crate) vram_gb: f64,
    pub(crate) driver: String,
    /// The date Windows reports for that driver, or "" when it has none.
    driver_date: String,
    pub(crate) ram_gb: f64,
    commit_gb: f64,
    cpu: String,
    cores: u32,
    threads: u32,
    os: String,
    avx2: bool,
    checks: Vec<Check>,
    verdict: String,
}

/// `6-12-2025` or `12-5-2024`, the way the driver key stores DriverDate, as "12 Jun 2025".
fn driver_date_of(raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return String::new();
    }
    let parts: Vec<&str> = raw.split('-').collect();
    let (Ok(month), Ok(day), Ok(year)) = (parts.first().unwrap_or(&"").parse::<u32>(), parts.get(1).unwrap_or(&"").parse::<u32>(), parts.get(2).unwrap_or(&"").parse::<u32>()) else {
        return raw.to_owned();
    };
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(1990..=2100).contains(&year) {
        return raw.to_owned();
    }
    format!("{day} {} {year}", MONTHS[(month - 1) as usize])
}

/// NVIDIA's driver number from Windows' (32.0.15.6614 is 566.14).
fn nvidia_driver(windows: &str) -> String {
    let digits: String = windows.chars().filter(char::is_ascii_digit).collect();
    if digits.len() < 5 {
        return windows.to_owned();
    }
    let last = &digits[digits.len() - 5..];
    format!("{}.{}", &last[..3], &last[3..])
}

/// Video memory in GB, and whether the card with the most of it is NVIDIA.
pub(crate) fn card() -> (f64, bool) {
    let sys = ask();
    (sys.vram_gb, sys.gpu.to_ascii_lowercase().contains("nvidia"))
}

/// `nvidia`, `amd`, `arc`, `intel`, or empty when the card is unknown.
pub(crate) fn gpu_vendor() -> String {
    let g = ask().gpu.to_ascii_lowercase();
    if g.contains("nvidia") {
        "nvidia"
    } else if g.contains("arc") {
        "arc"
    } else if g.contains("radeon") || g.contains("amd") {
        "amd"
    } else if g.contains("intel") {
        "intel"
    } else {
        ""
    }
    .into()
}

fn check(level: &str, title: &str, value: String, note: &str) -> Check {
    Check { level: level.into(), title: title.into(), value, note: note.into() }
}

pub(crate) fn ask() -> System {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(crate::CREATE_NO_WINDOW)
        .output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap_or(serde_json::Value::Null);
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let cards: Vec<&serde_json::Value> = match v.get("cards") {
        Some(serde_json::Value::Array(a)) => a.iter().collect(),
        Some(one @ serde_json::Value::Object(_)) => vec![one],
        _ => Vec::new(),
    };
    // The card with the most memory of its own is the one the game uses.
    let card = cards.iter().max_by(|a, b| {
        let va = a.get("vram").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let vb = b.get("vram").and_then(|x| x.as_f64()).unwrap_or(0.0);
        va.total_cmp(&vb)
    });
    let gpu = card.and_then(|c| c.get("name")).and_then(|x| x.as_str()).unwrap_or("Unknown").to_owned();
    let vram_gb = card.and_then(|c| c.get("vram")).and_then(|x| x.as_f64()).unwrap_or(0.0) / GB;
    let raw_driver = card.and_then(|c| c.get("driver")).and_then(|x| x.as_str()).unwrap_or("");
    let nvidia = gpu.to_ascii_lowercase().contains("nvidia");
    let driver = if nvidia { nvidia_driver(raw_driver) } else { raw_driver.to_owned() };
    let driver_date = driver_date_of(card.and_then(|c| c.get("date")).and_then(|x| x.as_str()).unwrap_or(""));

    let mut sys = System {
        gpu: gpu.clone(),
        vram_gb,
        driver,
        driver_date,
        ram_gb: v.get("ram").and_then(|x| x.as_f64()).unwrap_or(0.0) / GB,
        commit_gb: v.get("commit").and_then(|x| x.as_f64()).unwrap_or(0.0) / GB,
        cpu: v.get("cpu").and_then(|x| x.as_str()).unwrap_or("Unknown").trim().to_owned(),
        cores: v.get("cores").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        threads: v.get("threads").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        os: format!(
            "{} (build {})",
            v.get("os").and_then(|x| x.as_str()).unwrap_or("Windows").replace("Microsoft ", ""),
            v.get("build").and_then(|x| x.as_str()).unwrap_or("?")
        ),
        avx2: std::arch::is_x86_feature_detected!("avx2"),
        ..System::default()
    };

    let rtx = gpu.to_ascii_uppercase().contains("RTX");
    let gpu_check = if nvidia && rtx {
        check("ok", "Graphics card", gpu.clone(), "An NVIDIA RTX card: DLSS works")
    } else if nvidia {
        check("bad", "Graphics card", gpu.clone(), "Needs an RTX 20 or newer (mesh shaders)")
    } else {
        check("warn", "Graphics card", gpu.clone(), "Most builds are made for NVIDIA RTX; check the build's AMD fps on its page")
    };
    sys.checks.push(gpu_check);
    sys.checks.push(if sys.vram_gb >= 11.5 {
        check("ok", "Video memory", format!("{:.0} GB", sys.vram_gb), "Room for higher textures")
    } else if sys.vram_gb >= 7.5 {
        check("warn", "Video memory", format!("{:.0} GB", sys.vram_gb), "Works; keep textures low and ray tracing off")
    } else {
        check("bad", "Video memory", format!("{:.0} GB", sys.vram_gb), "Under 8 GB: expect stutter")
    });
    sys.checks.push(if sys.ram_gb >= 31.0 {
        check("ok", "System memory", format!("{:.0} GB", sys.ram_gb), "32 GB or more")
    } else {
        check("bad", "System memory", format!("{:.0} GB", sys.ram_gb), "Below the 32 GB most builds need")
    });
    sys.checks.push(if sys.commit_gb >= 60.0 {
        check("ok", "Commit limit", format!("{:.0} GB", sys.commit_gb), "RAM plus page file")
    } else {
        check("warn", "Commit limit", format!("{:.0} GB", sys.commit_gb), "Raise the page file so RAM plus page file is 64 GB or more")
    });
    sys.checks.push(if sys.avx2 {
        check("ok", "Processor", sys.cpu.clone(), &format!("{} cores, {} threads, AVX2", sys.cores, sys.threads))
    } else {
        check("bad", "Processor", sys.cpu.clone(), "No AVX2: the builds will not run")
    });
    sys.checks.push(check("ok", "Windows", sys.os.clone(), "Windows 10 or 11, 64-bit"));

    let bad = sys.checks.iter().filter(|c| c.level == "bad").count();
    let warn = sys.checks.iter().filter(|c| c.level == "warn").count();
    sys.verdict = if bad > 0 {
        "Something here will stop the builds or make them run badly".into()
    } else if warn > 0 {
        "Ready to play, with a few limits".into()
    } else {
        "Ready to play".into()
    };
    sys
}

#[tauri::command]
pub async fn system_info() -> System {
    tauri::async_runtime::spawn_blocking(ask).await.unwrap_or_default()
}
