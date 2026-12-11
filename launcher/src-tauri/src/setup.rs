//! The PC checks a build's own launcher would show before the first start:
//! the card, the driver, the page file, hardware GPU scheduling, which GPU
//! Windows gives this program, the shader heap, the game folder, the replacement
//! shaders, and programs that remap a controller. Each "Apply" does the real
//! change. Nothing is reported that was not read from this PC.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

use crate::install::{self, Install};
use crate::play;
use crate::CREATE_NO_WINDOW;

#[derive(Serialize)]
pub struct SetupRow {
    id: String,
    /// "ok", "warn", "bad" or "info".
    level: String,
    title: String,
    detail: String,
    /// "" when there is nothing to apply. Otherwise one of the actions `setup_apply` takes.
    action: String,
    action_label: String,
}

#[derive(Serialize)]
pub struct SetupReport {
    rows: Vec<SetupRow>,
    /// How many rows are not ok.
    todo: u32,
}

fn row(id: &str, level: &str, title: &str, detail: String, action: &str, action_label: &str) -> SetupRow {
    SetupRow {
        id: id.into(),
        level: level.into(),
        title: title.into(),
        detail,
        action: action.into(),
        action_label: action_label.into(),
    }
}

fn ps(script: &str) -> String {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default()
}

fn exe_of(inst: &Install) -> PathBuf {
    install::build_dir(&inst.id).join("app").join(&inst.exe)
}

fn shader_count(root: &Path) -> u64 {
    let mut n = 0u64;
    for dir in [root.join("shader-replace"), root.join("bin").join("shader-replace")] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if name.ends_with(".dxil") {
                n += 1;
            }
        }
    }
    n
}

fn other_has_saves(id: &str) -> bool {
    let Ok(rd) = std::fs::read_dir(install::builds_dir()) else { return false };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == id || !install::valid_id(&name) {
            continue;
        }
        let saves = install::data_dir(&name).join("7952987A").join("saves");
        if std::fs::read_dir(&saves).ok().is_some_and(|rd| rd.flatten().next().is_some()) {
            return true;
        }
    }
    false
}

/// How this build's NVIDIA profile command is doing: "ok", "need" (asks for admin), or "" if it has none.
fn nv_state(exe: &Path) -> &'static str {
    let stem = exe.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let mut cmd = Command::new(exe);
    if stem.starts_with("larp") {
        let mb = if crate::system::ask().vram_gb >= 11.5 { "2048" } else { "1024" };
        cmd.args(["nv-profile", "--mb", mb]);
    } else if stem == "vodka" {
        cmd.arg("nvprofile");
    } else {
        return "";
    }
    let out = cmd
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out.map(|o| o.status.code()) {
        // 0 = just set, 3 = already set. Both mean the profile is right.
        Ok(Some(0)) | Ok(Some(3)) => "ok",
        // 2 = needs administrator. Offer Apply.
        Ok(Some(2)) | Ok(Some(1)) | Ok(None) => "need",
        Err(_) => "need",
        Ok(Some(_)) => "need",
    }
}

fn report(id: &str) -> Result<SetupReport, String> {
    let inst = install::load(id).ok_or("not installed")?;
    let sys = crate::system::ask();
    let exe = exe_of(&inst);
    let root = exe.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| install::build_dir(id).join("app"));
    let mut rows = Vec::new();

    let nvidia = sys.gpu.to_ascii_lowercase().contains("nvidia");
    let rtx = sys.gpu.to_ascii_uppercase().contains("RTX");
    if nvidia && rtx {
        rows.push(row("gpu", "ok", "Graphics card", format!("{} · {:.0} GB", sys.gpu, sys.vram_gb), "", ""));
    } else if nvidia {
        rows.push(row("gpu", "warn", "Graphics card", format!("{} · {:.0} GB. Most of these builds want an RTX card.", sys.gpu, sys.vram_gb), "", ""));
    } else {
        rows.push(row("gpu", "warn", "Graphics card", format!("{} · {:.0} GB. Check this build's AMD or Intel numbers before you play.", sys.gpu, sys.vram_gb.max(0.0)), "", ""));
    }

    rows.push(row(
        "driver",
        if sys.driver.is_empty() { "warn" } else { "ok" },
        "Driver",
        if sys.driver.is_empty() { "Windows did not report a driver version.".into() } else { format!("Version {}.", sys.driver) },
        "",
        "",
    ));

    let console = if inst.prefs.console.is_empty() { play::config().console } else { inst.prefs.console.clone() };
    if sys.vram_gb > 0.0 && sys.vram_gb < 11.5 {
        if console == "series-s" {
            rows.push(row("vram", "ok", "Settings for this card", format!("{:.0} GB: Series S is the lighter picture, which is what a card this size wants.", sys.vram_gb), "", ""));
        } else {
            rows.push(row(
                "vram",
                "warn",
                "Settings for this card",
                format!("{:.0} GB. Series X asks the card for more. Series S is the lighter picture.", sys.vram_gb),
                "series-s",
                "Use Series S",
            ));
        }
    } else {
        rows.push(row("vram", "ok", "Settings for this card", format!("{:.0} GB. Series X fits.", sys.vram_gb), "", ""));
    }

    let page = ps("(Get-CimInstance Win32_ComputerSystem).AutomaticManagedPagefile");
    if page.eq_ignore_ascii_case("true") {
        rows.push(row("pagefile", "ok", "Windows page file", "System managed. Windows grows it when the game needs more memory.".into(), "", ""));
    } else if page.eq_ignore_ascii_case("false") {
        rows.push(row(
            "pagefile",
            "warn",
            "Windows page file",
            "A fixed size. If the game runs out of memory, let Windows manage the page file. Asks for administrator; a restart may be needed.".into(),
            "pagefile",
            "Let Windows manage it",
        ));
    } else {
        rows.push(row("pagefile", "info", "Windows page file", "Could not read the page file setting.".into(), "", ""));
    }

    if nvidia {
        match nv_state(&exe) {
            "ok" => rows.push(row("nv", "ok", "NVIDIA shader cache profile", "This build's driver profile is set.".into(), "", "")),
            "need" => rows.push(row(
                "nv",
                "warn",
                "NVIDIA shader cache profile",
                "The driver's shader heap starts at 512 MB. An 8 GB card can reset (0x887A0005) when that fills. Applying raises it for this build and asks for administrator.".into(),
                "nv",
                "Apply NVIDIA profile",
            )),
            _ => {}
        }
    }

    let pref = ps(&format!(
        "(Get-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences' -Name '{}' -ErrorAction SilentlyContinue).'{}'",
        exe.display().to_string().replace('\'', "''"),
        exe.display().to_string().replace('\'', "''")
    ));
    if pref.contains("GpuPreference=2") {
        rows.push(row("gpu-pref", "ok", "GPU used by this program", "Set to high performance.".into(), "", ""));
    } else if exe.is_file() {
        rows.push(row("gpu-pref", "warn", "GPU used by this program", "Not set to high performance. On a PC with two GPUs the game can land on the weaker one.".into(), "gpu", "Use high performance"));
    }

    let hags = ps("(Get-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers' -Name HwSchMode -ErrorAction SilentlyContinue).HwSchMode");
    if hags.trim() == "2" {
        rows.push(row("hags", "ok", "Hardware-accelerated GPU scheduling", "On.".into(), "", ""));
    } else {
        rows.push(row(
            "hags",
            "warn",
            "Hardware-accelerated GPU scheduling",
            "Off. DLSS frame generation does not run without it. Turning it on asks for administrator and a restart.".into(),
            "hags",
            "Turn on",
        ));
    }

    let game = play::config().game_dir;
    let game_exe = Path::new(&game).join(play::TITLE_EXE);
    if game_exe.is_file() {
        rows.push(row("game", "ok", "Game files", "The game folder is set.".into(), "", ""));
    } else {
        rows.push(row("game", "warn", "Game files", "Choose the game folder in Settings. It is the folder with the game's program.".into(), "", ""));
    }

    let shaders = shader_count(&root);
    if shaders > 0 {
        rows.push(row("shaders", "ok", "Shader replacements", format!("{shaders} shader files beside this build."), "", ""));
    } else if root.join("bin").join("larp.exe").is_file() {
        rows.push(row("shaders", "bad", "Shader replacements", "This build is missing bin\\shader-replace. It comes in the FULL zip.".into(), "", ""));
    } else {
        rows.push(row("shaders", "info", "Shader replacements", "This build has no shader-replace folder. It may not use one.".into(), "", ""));
    }

    let remappers = ps("Get-Process | Where-Object { $_.ProcessName -match 'ds4windows|rewasd|x360ce|joytokey|hidhide|steam' } | Select-Object -ExpandProperty ProcessName -Unique -First 6");
    if remappers.trim().is_empty() {
        rows.push(row("pads", "ok", "Controller remappers", "None running.".into(), "", ""));
    } else {
        let note = if remappers.to_ascii_lowercase().contains("steam") {
            " Vodka's FAQ: close Steam Input / DS4Windows / reWASD if the pad does nothing."
        } else {
            " They can swap buttons. Close them if the controls feel wrong."
        };
        rows.push(row("pads", "warn", "Controller remappers", format!("Running: {}.{}", remappers.replace('\n', ", "), note), "", ""));
    }

    let letter = root.to_string_lossy().chars().next().filter(|c| c.is_ascii_alphabetic()).unwrap_or('C');
    let free = ps(&format!("(Get-PSDrive -Name '{letter}').Free"));
    match free.trim().parse::<f64>().ok() {
        Some(bytes) => {
            let free_gb = bytes / (1024.0 * 1024.0 * 1024.0);
            rows.push(row(
                "disk",
                if free_gb >= 20.0 { "ok" } else { "warn" },
                "Memory and disk",
                format!("{:.0} GB RAM. {:.0} GB free on this build's drive.", sys.ram_gb, free_gb),
                "",
                "",
            ));
        }
        None => rows.push(row("disk", "info", "Memory and disk", format!("{:.0} GB RAM. Free space on this drive could not be read.", sys.ram_gb), "", "")),
    }

    let mine = install::data_dir(id).join("7952987A").join("saves");
    let empty = std::fs::read_dir(&mine).map(|rd| rd.flatten().next().is_none()).unwrap_or(true);
    if empty && other_has_saves(id) {
        rows.push(row(
            "from-larp",
            "info",
            "Coming from another build?",
            "A save from another installed build can be brought over on the Saves page. What is here is backed up first.".into(),
            "saves",
            "Open Saves",
        ));
    }

    let todo = rows.iter().filter(|r| r.level != "ok" && r.level != "info").count() as u32;
    Ok(SetupReport { rows, todo })
}

#[tauri::command]
pub async fn setup_status(id: String) -> Result<SetupReport, String> {
    if !install::valid_id(&id) {
        return Err("not a build".into());
    }
    tauri::async_runtime::spawn_blocking(move || report(&id)).await.map_err(|e| e.to_string())?
}

/// Starts an elevated PowerShell. The outer process must be able to show the UAC prompt,
/// so it is not created with CREATE_NO_WINDOW.
fn elevate(inner: &str) -> Result<(), String> {
    let arg = format!("-NoProfile -Command {inner}");
    Command::new("powershell")
        .args(["-NoProfile", "-Command", &format!("Start-Process powershell -Verb RunAs -ArgumentList {}", shell_quote(&arg))])
        .stdin(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

#[tauri::command]
pub fn setup_apply(id: String, action: String) -> Result<bool, String> {
    let mut inst = install::load(&id).ok_or("not installed")?;
    let exe = exe_of(&inst);
    match action.as_str() {
        "series-s" => {
            inst.prefs.console = "series-s".into();
            install::save(&inst)?;
            Ok(true)
        }
        "gpu" => {
            if !exe.is_file() {
                return Err("this build has no program yet".into());
            }
            let path = exe.display().to_string().replace('\'', "''");
            let script = format!(
                "New-Item -Path 'HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences' -Force | Out-Null; Set-ItemProperty -Path 'HKCU:\\Software\\Microsoft\\DirectX\\UserGpuPreferences' -Name '{path}' -Value 'GpuPreference=2;'"
            );
            let out = Command::new("powershell")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .stdin(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .map_err(|e| e.to_string())?;
            if out.status.success() { Ok(true) } else { Err("Windows did not save the GPU choice.".into()) }
        }
        "pagefile" => {
            elevate("$cs = Get-CimInstance Win32_ComputerSystem; $cs.AutomaticManagedPagefile = $true; Set-CimInstance -InputObject $cs")?;
            Ok(true)
        }
        "hags" => {
            elevate("Set-ItemProperty -Path HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers -Name HwSchMode -Type DWord -Value 2")?;
            Ok(true)
        }
        "nv" => {
            if !exe.is_file() {
                return Err("this build has no program yet".into());
            }
            let stem = exe.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
            let mb = if crate::system::ask().vram_gb >= 11.5 { "2048" } else { "1024" };
            let path = exe.display().to_string().replace('\'', "''");
            let inner = if stem.starts_with("larp") {
                format!("Start-Process -FilePath '{path}' -ArgumentList 'nv-profile','--mb','{mb}' -Wait -Verb RunAs")
            } else {
                format!("Start-Process -FilePath '{path}' -ArgumentList 'nvprofile' -Wait -Verb RunAs")
            };
            // Nested elevation: the outer elevate already is RunAs; run the program elevated directly.
            Command::new("powershell")
                .args(["-NoProfile", "-Command", &format!("Start-Process powershell -Verb RunAs -ArgumentList '-NoProfile','-Command',{}", shell_quote(&inner))])
                .stdin(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            Ok(true)
        }
        _ => Err("that is not a setup this launcher applies".into()),
    }
}
