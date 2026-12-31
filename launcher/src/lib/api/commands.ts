// One typed function per Rust command. Nothing else in the app calls `invoke`.
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { commandDone } from "$lib/stores/changes.svelte";

/** Every call goes through here: a command that changed data tells the pages that show it. */
async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const out = await tauriInvoke<T>(cmd, args);
  commandDone(cmd);
  return out;
}
import type {
  SavesView,
  DiskReport,
  Accent,
  BuildMods,
  BuildOption,
  CliView,
  TitlePreset,
  TitleView,
  PwMods,
  BuildPrefs,
  BuildUpdate,
  ConsoleKind,
  Controls,
  GitHubInfo,
  Brought,
  ExpStatus,
  Install,
  KelvaroqField,
  LaunchMode,
  LauncherUpdate,
  LogTail,
  ModInfo,
  ModSetting,
  PortWatch,
  Readme,
  Session,
  SimStatus,
  LivePlay,
  PcMeters,
  Status,
  SettingsPack,
  SystemInfo,
  Toolchain,
  ModProfiles,
  ControlsFile,
  CrashEntry,
  SaveSource,
  ShaderStatus,
  ReleaseNote,
  RuntimeList,
  SetupReport,
  Servers,
} from "$lib/types";

/** The Rust side reports errors as plain strings. */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Something went wrong";
}

export interface Choices {
  console?: ConsoleKind;
  controls?: Controls;
  selected?: string;
  minimize?: boolean;
  accent?: Accent;
  theme?: string;
  experimental?: boolean;
}

export interface ReleaseFile {
  id: string;
  name: string;
  repo: string;
  tag: string;
  asset: string;
  url: string;
  size: number;
  digest: string;
}

export interface LaunchChoice {
  id: string;
  launch: LaunchMode;
  exe: string;
  args: string;
  prefs: BuildPrefs;
}

export const api = {
  // launcher
  status: () => invoke<Status>("launcher_status"),
  chooseGame: () => invoke<Status>("choose_game"),
  saves: (build: string | null) => invoke<SavesView>("saves_list", { build }),
  saveApply: (save: string, build: string | null) => invoke<SavesView>("save_apply", { save, build }),
  saveKeep: (name: string, build: string | null) => invoke<SavesView>("save_keep", { name, build }),
  saveForget: (save: string, build: string | null) => invoke<SavesView>("save_forget", { save, build }),
  chooseSaveDir: (build: string | null) => invoke<SavesView>("choose_save_dir", { build }),
  resetSaveDir: (build: string | null) => invoke<SavesView>("reset_save_dir", { build }),
  saveRename: (save: string, name: string, build: string | null) => invoke<SavesView>("save_rename", { save, name, build }),
  /** Asks where to write the zip; false when the player cancelled. */
  saveExport: (save: string, build: string | null) => invoke<boolean>("save_export", { save, build }),
  saveImportZip: (build: string | null) => invoke<SavesView>("save_import_zip", { build }),
  saveImportDir: (build: string | null) => invoke<SavesView>("save_import_dir", { build }),
  saveSources: () => invoke<SaveSource[]>("save_sources"),
  saveImportSource: (path: string, build: string | null) => invoke<SavesView>("save_import_source", { path, build }),
  savePicture: (save: string, clear: boolean, build: string | null) => invoke<SavesView>("save_picture", { save, clear, build }),
  openSaves: (build: string | null, what?: string | null) => invoke<void>("open_saves", { build, what: what ?? null }),
  setChoices: (choices: Choices) => invoke<Status>("set_choices", { choices }),
  settingsPacks: () => invoke<SettingsPack[]>("settings_packs"),
  saveSettingsPack: (name: string) => invoke<SettingsPack[]>("save_settings_pack", { name }),
  deleteSettingsPack: (name: string) => invoke<SettingsPack[]>("delete_settings_pack", { name }),
  loadSettingsPack: (name: string) => invoke<{ status: Status; note: string }>("load_settings_pack", { name }),
  exportSettingsPack: (name: string) => invoke<boolean>("export_settings_pack", { name }),
  importSettingsPack: () => invoke<{ status: Status; note: string } | null>("import_settings_pack"),
  openRoot: () => invoke<void>("open_root"),
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  checkUpdate: () => invoke<LauncherUpdate>("check_update"),
  /** Downloads the newer launcher's installer, checks it, starts it and closes the launcher. */
  installUpdate: () => invoke<void>("install_update"),
  systemInfo: () => invoke<SystemInfo>("system_info"),
  toolchain: () => invoke<Toolchain>("toolchain"),

  // web
  portwatch: (force = false) => invoke<PortWatch>("portwatch_data", { force }),
  github: (repo: string, force = false) => invoke<GitHubInfo>("github_info", { repo, force }),

  // builds
  installed: () => invoke<Install[]>("installed"),
  reorderInstalls: (ids: string[]) => invoke<Install[]>("reorder_installs", { ids }),
  installRelease: (file: ReleaseFile) => invoke<void>("install_release", { file }),
  buildSource: (id: string, name: string, repo: string, branch: string) => invoke<void>("build_source", { id, name, repo, branch }),
  jobsRunning: () => invoke<string[]>("jobs_running"),
  cancelJob: (id: string) => invoke<void>("cancel_job", { id }),
  setLaunch: (choice: LaunchChoice) => invoke<Install>("set_launch", { choice }),
  cliOptions: (id: string) => invoke<CliView>("cli_options", { id }),
  setCliOption: (id: string, flag: string, value: string) => invoke<Install>("set_cli_option", { id, flag, value }),
  rescan: (id: string) => invoke<Install>("rescan", { id }),
  uninstall: (id: string) => invoke<void>("uninstall", { id }),
  buildUpdates: (force = false) => invoke<BuildUpdate[]>("build_updates", { force }),
  buildOptions: (id: string) => invoke<BuildOption[]>("build_options", { id }),
  setBuildOption: (id: string, key: string, value: string) => invoke<BuildOption[]>("set_build_option", { id, key, value }),
  titleSettings: (id: string) => invoke<TitleView>("title_settings", { id }),
  setTitleSetting: (id: string, key: string, value: string) => invoke<TitleView>("set_title_setting", { id, key, value }),
  resetTitleSettings: (id: string, section: string | null) => invoke<TitleView>("reset_title_settings", { id, section }),
  setTitlePreset: (id: string, preset: TitlePreset) => invoke<TitleView>("set_title_preset", { id, preset }),
  discardPendingSettings: (id: string) => invoke<TitleView>("discard_pending_settings", { id }),
  portwatchMods: (force = false) => invoke<PwMods>("portwatch_mods", { force }),

  // servers
  servers: (force = false) => invoke<Servers>("servers_list", { force }),
  serverJoin: (id: string) => invoke<void>("server_join", { id }),

  // play
  play: (id: string, noMods = false) => invoke<Status>("play", { id, noMods }),
  shortcutPlay: () => invoke<Status | null>("shortcut_play"),
  stop: () => invoke<Status>("stop"),
  runScript: (id: string, script: string) => invoke<void>("run_script", { id, script }),
  nvProfile: (id: string, mb: 1024 | 2048) => invoke<void>("nv_profile", { id, mb }),
  logTail: (id: string, source?: string | null) => invoke<LogTail>("log_tail", { id, source: source ?? null }),
  openBuild: (id: string, what: "app" | "logs" | "src" | "mods" | "scripts") => invoke<void>("open_build", { id, what }),
  openGameDir: () => invoke<void>("open_game_dir"),
  readme: (id: string) => invoke<Readme | null>("build_readme", { id }),
  image: (key: string) => invoke<string | null>("build_image", { key }),

  // mods
  modCatalog: (force = false) => invoke<ModInfo[]>("mod_catalog", { force }),
  modInstall: (modId: string, build: string) => invoke<string>("mod_install", { modId, build }),
  modUninstall: (modId: string, build: string) => invoke<void>("mod_uninstall", { modId, build }),
  buildMods: (id: string) => invoke<BuildMods>("build_mods", { id }),
  setModFile: (id: string, rel: string, on: boolean) => invoke<BuildMods>("set_mod_file", { id, rel, on }),
  modSettings: (id: string, modId: string) => invoke<ModSetting[]>("mod_settings", { id, modId }),
  saveModSetting: (id: string, modId: string, rel: string, text: string) => invoke<void>("save_mod_setting", { id, modId, rel, text }),

  modProfiles: (id: string) => invoke<ModProfiles>("mod_profiles", { id }),
  saveModProfile: (id: string, name: string) => invoke<ModProfiles>("save_mod_profile", { id, name }),
  applyModProfile: (id: string, name: string) => invoke<ModProfiles>("apply_mod_profile", { id, name }),
  deleteModProfile: (id: string, name: string) => invoke<ModProfiles>("delete_mod_profile", { id, name }),
  setAllMods: (id: string, on: boolean) => invoke<BuildMods>("set_all_mods", { id, on }),

  // controls, crashes, shaders, release notes
  controls: (id: string) => invoke<ControlsFile>("controls_get", { id }),
  saveControls: (id: string, bindings: Record<string, string>, options: Record<string, string>) => invoke<ControlsFile>("controls_save", { id, bindings, options }),
  controlsPreset: (id: string, preset: "classic" | "modern") => invoke<ControlsFile>("controls_preset", { id, preset }),
  crashReport: (id: string) => invoke<CrashEntry[]>("crash_report", { id }),
  shaderStatus: (id: string) => invoke<ShaderStatus>("shader_status", { id }),
  shaderPrepare: (id: string) => invoke<string>("shader_prepare", { id }),
  shaderClear: (id: string) => invoke<ShaderStatus>("shader_clear", { id }),
  experimentalStatus: (id: string) => invoke<ExpStatus>("experimental_status", { id }),
  experimentalSet: (id: string, feature: string, on: boolean) => invoke<ExpStatus>("experimental_set", { id, feature, on }),
  broughtList: (id: string) => invoke<Brought>("brought_list", { id }),
  broughtCopy: (id: string, kind: string, from: string) => invoke<string>("brought_copy", { id, kind, from }),
  runtimeStatus: (id: string) => invoke<RuntimeList>("runtime_status", { id }),
  runtimeInstall: (id: string, component: string) => invoke<string>("runtime_install", { id, component }),
  runtimeImport: (id: string) => invoke<RuntimeList>("runtime_import", { id }),
  runtimeFolder: (id: string, component: string) => invoke<boolean>("runtime_folder", { id, component }),
  setupStatus: (id: string) => invoke<SetupReport>("setup_status", { id }),
  setupApply: (id: string, action: string) => invoke<boolean>("setup_apply", { id, action }),
  importBuild: () => invoke<string>("import_build"),
  notesPending: () => invoke<ReleaseNote[]>("notes_pending"),
  notesSeen: (keys: string[]) => invoke<void>("notes_seen", { keys }),
  releaseNotes: (id: string | null, force = false) => invoke<ReleaseNote[]>("release_notes", { id, force }),

  // sessions
  sessions: () => invoke<Session[]>("sessions"),
  clearSessions: () => invoke<void>("clear_sessions"),
  deleteSession: (build: string, started: number) => invoke<void>("delete_session", { build, started }),
  setSessionNote: (build: string, started: number, note: string) => invoke<boolean>("set_session_note", { build, started, note }),
  livePlay: () => invoke<LivePlay | null>("live_play"),
  simStatus: (id: string) => invoke<SimStatus>("sim_status", { id }),
  kelvaroqGraphics: (id: string) => invoke<KelvaroqField[]>("kelvaroq_graphics", { id }),
  setKelvaroqGraphics: (id: string, key: string, value: string) => invoke<KelvaroqField[]>("set_kelvaroq_graphics", { id, key, value }),
  pcMeters: () => invoke<PcMeters>("pc_meters"),
  saveUseSlot: (build: string | null, slot: string) => invoke<SavesView>("save_use_slot", { build, slot }),
  /** With `quick`, the last measured report (null if none yet) without measuring. */
  diskUsage: (quick = false) => invoke<DiskReport | null>("disk_usage", { quick }),
  diskClean: (build: string | null, part: string) => invoke<DiskReport>("disk_clean", { build, part }),
};
