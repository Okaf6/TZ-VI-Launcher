//! TZ-VI Launcher: the community builds of the Xbox Series game for PC, from
//! PortWatch's top list (https://portwatch-vi.xyz). It shows each build's
//! measured stats, installs a build from its GitHub release or builds it from
//! its source with cargo, and starts it on the game folder the user picked.
//! Everything it keeps is under `%LOCALAPPDATA%\tzvi-launcher`.

mod achievements;
mod brought;
mod cli_help;
mod images;
mod install;
mod kelvaroq;
mod controls;
mod crash;
mod disk;
mod experimental;
mod look;
mod mods;
mod net;
mod notes;
mod options;
mod overlay;
mod play;
mod profiles;
mod fps;
mod revive_cfg;
mod runtimes;
mod saves;
mod servers;
mod setup;
mod shaders;
mod sessions;
mod simpatch;
mod sky;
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

/// Lowers the calling thread (the launcher's watchers while a game runs), so it never takes
/// time from the game. The window's own thread keeps normal priority: a whole process at
/// below normal (and under EcoQoS) gets almost no time next to a game that keeps every core
/// busy, and the window then stops drawing and cannot be moved.
pub(crate) fn background_thread() {
    // SAFETY: the pseudo handle of the calling thread.
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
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
        .setup(|app| {
            look::apply(app);
            play::read_shortcut_args();
            // A run without mods the launcher did not see end: its mods go back.
            std::thread::spawn(|| {
                mods::restore_all_paused();
                crate::experimental::sync_all();
            });
            Ok(())
        })
        // The window starts hidden and shows once the page has painted, so it never flashes
        // white or see-through.
        .on_page_load(|webview, payload| {
            if webview.label() == "main" && matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                let _ = webview.window().show();
            }
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { .. } = event {
                    use tauri::Manager;
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            open_root,
            net::portwatch_data,
            net::github_info,
            install::installed,
            install::reorder_installs,
            install::install_release,
            install::build_source,
            install::toolchain,
            install::jobs_running,
            install::cancel_job,
            install::set_launch,
            cli_help::cli_options,
            cli_help::set_cli_option,
            install::rescan,
            install::uninstall,
            play::launcher_status,
            play::choose_game,
            play::set_choices,
            profiles::settings_packs,
            profiles::save_settings_pack,
            profiles::delete_settings_pack,
            profiles::load_settings_pack,
            profiles::export_settings_pack,
            profiles::import_settings_pack,
            play::play,
            play::shortcut_play,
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
            saves::save_use_slot,
            saves::save_keep,
            saves::save_forget,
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
            servers::servers_list,
            servers::server_join,
            sessions::sessions,
            sessions::clear_sessions,
            sessions::delete_session,
            sessions::set_session_note,
            play::live_play,
            simpatch::sim_status,
            kelvaroq::kelvaroq_graphics,
            kelvaroq::set_kelvaroq_graphics,
            overlay::pc_meters,
            disk::disk_usage,
            disk::disk_clean,
            updates::build_updates,
            mods::mod_profiles,
            mods::save_mod_profile,
            mods::apply_mod_profile,
            mods::delete_mod_profile,
            mods::set_all_mods,
            controls::controls_get,
            controls::controls_save,
            controls::controls_preset,
            crash::crash_report,
            saves::save_rename,
            saves::save_export,
            saves::save_import_zip,
            saves::save_import_dir,
            saves::save_sources,
            saves::save_import_source,
            saves::save_picture,
            shaders::shader_status,
            brought::brought_list,
            brought::brought_copy,
            shaders::shader_prepare,
            shaders::shader_clear,
            runtimes::runtime_status,
            runtimes::runtime_install,
            runtimes::runtime_import,
            runtimes::runtime_folder,
            setup::setup_status,
            setup::setup_apply,
            install::import_build,
            notes::notes_pending,
            notes::notes_seen,
            notes::release_notes,
            experimental::experimental_status,
            experimental::experimental_set,
        ])
        .run(tauri::generate_context!())
        .expect("the launcher window could not start");
}
