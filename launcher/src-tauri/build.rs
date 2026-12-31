// The app's commands are listed here so Tauri makes a permission for each one. The window may
// call only those its capability (capabilities/default.json) allows; nothing else gets through.
const COMMANDS: &[&str] = &[
    "open_root",
    "portwatch_data",
    "github_info",
    "installed",
    "reorder_installs",
    "install_release",
    "build_source",
    "toolchain",
    "jobs_running",
    "cancel_job",
    "set_launch",
    "cli_options",
    "set_cli_option",
    "rescan",
    "uninstall",
    "launcher_status",
    "choose_game",
    "set_choices",
    "settings_packs",
    "save_settings_pack",
    "delete_settings_pack",
    "load_settings_pack",
    "export_settings_pack",
    "import_settings_pack",
    "play",
    "shortcut_play",
    "stop",
    "run_script",
    "nv_profile",
    "log_tail",
    "open_build",
    "open_game_dir",
    "build_readme",
    "build_image",
    "system_info",
    "check_update",
    "install_update",
    "open_url",
    "build_options",
    "set_build_option",
    "title_settings",
    "set_title_setting",
    "reset_title_settings",
    "set_title_preset",
    "discard_pending_settings",
    "portwatch_mods",
    "mod_catalog",
    "mod_install",
    "mod_uninstall",
    "build_mods",
    "set_mod_file",
    "mod_settings",
    "save_mod_setting",
    "servers_list",
    "server_join",
    "sessions",
    "clear_sessions",
    "delete_session",
    "set_session_note",
    "live_play",
    "sim_status",
    "kelvaroq_graphics",
    "set_kelvaroq_graphics",
    "pc_meters",
    "disk_usage",
    "disk_clean",
    "build_updates",
    "saves_list",
    "save_apply",
    "save_use_slot",
    "save_keep",
    "save_forget",
    "choose_save_dir",
    "reset_save_dir",
    "open_saves",
    "mod_profiles",
    "save_mod_profile",
    "apply_mod_profile",
    "delete_mod_profile",
    "set_all_mods",
    "controls_get",
    "controls_save",
    "controls_preset",
    "crash_report",
    "save_rename",
    "save_export",
    "save_import_zip",
    "save_import_dir",
    "save_sources",
    "save_import_source",
    "save_picture",
    "shader_status",
    "brought_list",
    "brought_copy",
    "shader_prepare",
    "shader_clear",
    "runtime_status",
    "runtime_install",
    "runtime_import",
    "runtime_folder",
    "setup_status",
    "setup_apply",
    "import_build",
    "notes_pending",
    "notes_seen",
    "release_notes",
    "experimental_status",
    "experimental_set",
];

fn main() {
    saves::pack();
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)))
        .expect("tauri build step failed");
}

/// The saves baked into the launcher. They come from `launcher/saves/<id>/` (`save.json`,
/// `slots/<Slot~hash>/v<N>/{0,1,manifest}`, and `storage/` beside them), which is never committed:
/// it is game data. Without that folder the launcher simply has no built-in saves. Files with the
/// same bytes are stored once.
mod saves {
    use std::collections::HashMap;
    use std::fmt::Write;
    use std::path::{Path, PathBuf};

    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<_> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
        entries.sort();
        for p in entries {
            if p.is_dir() {
                files(&p, out);
            } else {
                out.push(p);
            }
        }
    }

    pub fn pack() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("saves");
        println!("cargo:rerun-if-changed={}", src.display());
        let mut packs: Vec<(i64, String, String, String, Vec<(String, usize)>, Vec<(String, usize)>)> = Vec::new();
        let mut blobs: Vec<PathBuf> = Vec::new();
        let mut seen: HashMap<Vec<u8>, usize> = HashMap::new();
        for entry in std::fs::read_dir(&src).map(|d| d.flatten().collect::<Vec<_>>()).unwrap_or_default() {
            let dir = entry.path();
            let Ok(meta) = std::fs::read(dir.join("save.json")) else { continue };
            let meta: serde_json::Value = serde_json::from_slice(&meta).expect("save.json");
            let id = entry.file_name().to_string_lossy().into_owned();
            let mut index = |root: &Path| -> Vec<(String, usize)> {
                let mut list = Vec::new();
                files(root, &mut list);
                let mut out = Vec::new();
                for f in list {
                    let bytes = std::fs::read(&f).expect("save file");
                    let n = *seen.entry(bytes).or_insert_with(|| {
                        blobs.push(f.clone());
                        blobs.len() - 1
                    });
                    let rel = f.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                    out.push((rel, n));
                }
                out
            };
            packs.push((
                meta["order"].as_i64().unwrap_or(99),
                id,
                meta["name"].as_str().unwrap_or("").to_string(),
                meta["about"].as_str().unwrap_or("").to_string(),
                index(&dir.join("slots")),
                index(&dir.join("storage")),
            ));
        }
        packs.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut code = String::from("pub static BLOBS: &[&[u8]] = &[\n");
        for b in &blobs {
            let _ = writeln!(code, "    include_bytes!({:?}),", b.canonicalize().unwrap().display().to_string());
        }
        code.push_str("];\npub static PACKS: &[Pack] = &[\n");
        for (_, id, name, about, files, storage) in &packs {
            let _ = writeln!(code, "    Pack {{ id: {id:?}, name: {name:?}, about: {about:?}, files: &[");
            for (rel, n) in files {
                let _ = writeln!(code, "        ({rel:?}, {n}),");
            }
            code.push_str("    ], storage: &[\n");
            for (rel, n) in storage {
                let _ = writeln!(code, "        ({rel:?}, {n}),");
            }
            code.push_str("    ] },\n");
        }
        code.push_str("];\n");
        let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("saves_pack.rs");
        std::fs::write(out, code).expect("write saves_pack.rs");
    }
}
