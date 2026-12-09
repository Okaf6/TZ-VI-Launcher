// One typed function per Rust command. Nothing else in the app calls `invoke`.
import { invoke } from "@tauri-apps/api/core";
import type {
  SavesView,
  Accent,
  BuildMods,
  BuildOption,
  TitlePreset,
  TitleView,
  PwMods,
  BuildPrefs,
  BuildUpdate,
  ConsoleKind,
  Controls,
  GitHubInfo,
  Install,
  LaunchMode,
  LauncherUpdate,
  LogTail,
  ModInfo,
  ModSetting,
  PortWatch,
  Readme,
  Session,
  Status,
  SystemInfo,
  Toolchain,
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
  chooseSaveDir: (build: string | null) => invoke<SavesView>("choose_save_dir", { build }),
  resetSaveDir: (build: string | null) => invoke<SavesView>("reset_save_dir", { build }),
  openSaves: (build: string | null, what?: "backups") => invoke<void>("open_saves", { build, what: what ?? null }),
  setChoices: (choices: Choices) => invoke<Status>("set_choices", { choices }),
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
  installRelease: (file: ReleaseFile) => invoke<void>("install_release", { file }),
  buildSource: (id: string, name: string, repo: string, branch: string) => invoke<void>("build_source", { id, name, repo, branch }),
  jobsRunning: () => invoke<string[]>("jobs_running"),
  cancelJob: (id: string) => invoke<void>("cancel_job", { id }),
  setLaunch: (choice: LaunchChoice) => invoke<Install>("set_launch", { choice }),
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

  // play
  play: (id: string) => invoke<Status>("play", { id }),
  stop: () => invoke<Status>("stop"),
  runScript: (id: string, script: string) => invoke<void>("run_script", { id, script }),
  nvProfile: (id: string, mb: 1024 | 2048) => invoke<void>("nv_profile", { id, mb }),
  logTail: (id: string) => invoke<LogTail>("log_tail", { id }),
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

  // sessions
  sessions: () => invoke<Session[]>("sessions"),
  clearSessions: () => invoke<void>("clear_sessions"),
};
