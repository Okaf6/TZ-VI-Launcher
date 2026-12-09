//! TZ-VI Launcher: the community builds of the Xbox Series game for PC, from
//! PortWatch's top list (https://portwatch-vi.xyz). It shows each build's
//! measured stats, installs a build from its GitHub release or builds it from
//! its source with cargo, and starts it on the game folder the user picked.
//! Everything it keeps is under `%LOCALAPPDATA%\tzvi-launcher`.

mod images;
mod install;
mod mods;
mod net;
mod options;
mod play;
mod fps;
mod saves;
mod sessions;
mod system;
mod update;
mod updates;

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;

pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct AppState {
    run: Mutex<Option<play::Run>>,
}

/// `%LOCALAPPDATA%\tzvi-launcher`: settings, cache and the installed builds.
pub(crate) fn root() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("tzvi-launcher")
}

pub(crate) fn kill_tree(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

/// While a game runs the launcher steps aside: lower priority and Windows' power
/// throttling, so it takes no CPU time the game could use.
pub(crate) fn quiet(on: bool) {
    // SAFETY: our own process handle and a filled-in state of the size given.
    unsafe {
        use windows_sys::Win32::System::Threading::{
            BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess, NORMAL_PRIORITY_CLASS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetPriorityClass,
            SetProcessInformation,
        };
        let me = GetCurrentProcess();
        SetPriorityClass(me, if on { BELOW_NORMAL_PRIORITY_CLASS } else { NORMAL_PRIORITY_CLASS });
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        };
        SetProcessInformation(
            me,
            ProcessPowerThrottling,
            (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

#[tauri::command]
fn open_root() -> Result<(), String> {
    let dir = root();
    let _ = std::fs::create_dir_all(&dir);
    Command::new("explorer").arg(dir).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState { run: Mutex::new(None) })
        .manage(install::Jobs::default())
        .invoke_handler(tauri::generate_handler![
            open_root,
            net::portwatch_data,
            net::github_info,
            install::installed,
            install::install_release,
            install::build_source,
            install::toolchain,
            install::jobs_running,
            install::cancel_job,
            install::set_launch,
            install::rescan,
            install::uninstall,
            play::launcher_status,
            play::choose_game,
            play::set_choices,
            play::play,
            play::stop,
            play::run_script,
            play::nv_profile,
            play::log_tail,
            play::open_build,
            play::open_game_dir,
            play::build_readme,
            images::build_image,
            saves::saves_list,
            saves::save_apply,
            saves::choose_save_dir,
            saves::reset_save_dir,
            saves::open_saves,
            system::system_info,
            update::check_update,
            update::install_update,
            update::open_url,
            options::build_options,
            options::set_build_option,
            options::title_settings,
            options::set_title_setting,
            options::reset_title_settings,
            options::set_title_preset,
            options::discard_pending_settings,
            mods::portwatch_mods,
            mods::mod_catalog,
            mods::mod_install,
            mods::mod_uninstall,
            mods::build_mods,
            mods::set_mod_file,
            mods::mod_settings,
            mods::save_mod_setting,
            sessions::sessions,
            sessions::clear_sessions,
            updates::build_updates,
        ])
        .run(tauri::generate_context!())
        .expect("the launcher window could not start");
}
