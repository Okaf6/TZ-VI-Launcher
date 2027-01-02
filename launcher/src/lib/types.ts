// The shapes the Rust commands return. Kept in step with src-tauri/src/*.rs.

export type ConsoleKind = "series-s" | "series-x";
export type Controls = "auto" | "mnk" | "xbox" | "ps";
export type Accent = "violet" | "pink" | "cyan" | "lime" | "amber";
export type LaunchMode = "script" | "exe";

export interface Config {
  game_dir: string;
  console: ConsoleKind;
  controls: Controls;
  selected: string;
  minimize: boolean;
  accent: Accent;
  /** The window theme. Missing on a launcher that has not picked one yet. */
  theme?: string;
  /** The shared save folder, or "" for each build's own. */
  save_dir: string;
  /** Extra features that are still being tried. Off until turned on. */
  experimental?: boolean;
}

/** Whether the TZ-VI menu is in the selected build's mods folder. */
export interface ExpStatus {
  /** The menu's own switch. */
  menu: boolean;
  /** The aircraft height cap. */
  sky: boolean;
  /** What the height cap last did, or why it is waiting. */
  sky_note: string;
  /** ViceHook.dll is in that mods folder. */
  hook: boolean;
  /** The loader sits beside the program. */
  loader: boolean;
  installed: boolean;
  mods: string;
  note: string;
}

/** One reading of this PC, for the graphs beside the console log. */
export interface PcMeters {
  cpu: number | null;
  ram_used: number;
  ram_total: number;
  gpu: number | null;
  vram_used: number | null;
  vram_total: number | null;
}

/** A saved setup, kept under the launcher's data folder. */
export interface SettingsPack {
  name: string;
  saved: number;
  builds: number;
}

export interface Status {
  version: string;
  config: Config;
  game_ok: boolean;
  running: string | null;
  started: number | null;
  root: string;
  /** Windows 11 draws Mica under the window. */
  mica: boolean;
}

export interface BuildPrefs {
  console: "" | ConsoleKind;
  vicex: boolean;
  intro: boolean;
  /** Ultimate Edition entitlement → `LARP_OWNED` 9PN4LLBR8RCH. */
  ultimate_edition: boolean;
  /** Vice City Pack entitlement → `LARP_OWNED` 9PLVSSH8849X. */
  vice_city_pack: boolean;
  async_compute: boolean;
  lazy_pipelines: boolean;
  subrender_workers: number;
  /** Auto when null. */
  mip_bias: number | null;
  stream_budget: number | null;
  card_budget: number | null;
  kept_mips_mb: number | null;
  dstorage_cache_gb: number | null;
  ultrawide: boolean;
  allow_tearing: boolean;
  vsync: boolean;
  weather_fix: boolean;
  ds_triggers: boolean;
  ds_haptics: boolean;
  ds_trigger_strength: string;
  ds_lightbar: string;
  mfg_unlocker: string;
  shader_replace: string;
  /** Output size (`LARP_RESOLUTION`). Empty keeps the build's own default. */
  resolution?: string;
  /** Raise the simulation-step cap while vodka or larp is running. */
  sim_patch?: boolean;
  /** 70 to 250. The game's own cap is 66.67. */
  sim_cap_ms?: number;
  /** ReVive: "" default, "8" or "4" ms. */
  fix_pipeline_ms?: string;
  /** ReVive: "" fast cores, "free", or "ccd". */
  fix_cores?: string;
  fix_fg_hudless?: boolean;
  fix_dred?: boolean;
}

export interface SimStatus {
  running: boolean;
  current_ms: number | null;
  message: string;
}

export interface ModRecord {
  id: string;
  version: string;
  files: string[];
  chained: string | null;
  installed: number;
  /** For mods from PortWatch's list. */
  name?: string | null;
}

export interface Install {
  id: string;
  name: string;
  repo: string;
  kind: "release" | "source" | "import";
  version: string;
  asset: string;
  sha256: string;
  installed: number;
  exe: string;
  args: string;
  exes: string[];
  scripts: string[];
  launch: LaunchMode;
  prefs: BuildPrefs;
  mods: ModRecord[];
  has_script: boolean;
  /** The build's starter accepts an intro switch. */
  has_intro: boolean;
}

/** One switch from a build's own `--help`, and the value Play will pass. */
export interface CliFlag {
  flag: string;
  kind: "switch" | "choice" | "text" | string;
  choices: string[];
  default: string;
  value: string;
  about: string;
}

export interface CliView {
  command: string;
  flags: CliFlag[];
}

export interface BuildOption {
  key: string;
  value: string;
  default: string;
  about: string;
  choices: string[];
  hint: string;
}

/** Pipelines, shaders, saves or picture settings a PortWatch build already kept outside the launcher. */
export interface BroughtPiece {
  kind: "cache" | "saves" | "settings";
  from: string;
  /** The path with `%LOCALAPPDATA%` or `%APPDATA%` in front. */
  place: string;
  detail: string;
  bytes: number;
}

export interface Brought {
  pieces: BroughtPiece[];
}

/** One key of Kelvaroq's graphics.json, the file its window and F10 share. */
export interface KelvaroqField {
  key: string;
  group: string;
  label: string;
  kind: "choice" | "switch" | "number" | string;
  choices: string[];
  default: string;
  /** Empty when the file leaves the key out, so Kelvaroq uses its own default. */
  value: string;
}

/** One key of the game's own settings.ini, the file its F10 menu writes. */
export interface TitleSetting {
  section: string;
  key: string;
  value: string;
  about: string;
  choices: string[];
  /** The environment variable that wins over this key, e.g. LARP_FRAME_RATE. */
  env: string;
}

/** The game's settings.ini as the launcher sees it. */
export interface TitleView {
  settings: TitleSetting[];
  /** Changes waiting for the game to close: key → value. */
  pending: Record<string, string>;
  /** The game's own value behind "default", where its log named it. */
  defaults: Record<string, string>;
  /** Keys set by something else at start: "option:<key>", "starter" or "launcher". */
  fixed: Record<string, string>;
  /** The preset the values match. */
  preset: TitlePreset | null;
  /** When the game last wrote the file. */
  stamp: number;
}

export type TitlePreset = "ultra-low" | "low" | "medium" | "high" | "very-high" | "ultra-high" | "max" | "lab";

export interface PwModWorks {
  build: string;
  name: string;
  yes: number;
  n: number;
}

/** One mod from PortWatch's Mods page. */
export interface PwMod {
  id: string;
  name: string;
  repo: string;
  category: string;
  likes: number;
  stars: number;
  description: string;
  lead: string;
  release: string | null;
  released: string | null;
  works: PwModWorks[];
  /** The launcher's own catalog id for the same repository, which it can install. */
  catalog: string | null;
  /** The project's own page. */
  page: string;
}

/** One of AmericasM's public servers. Its owner writes the texts. */
export interface Server {
  id: string;
  name: string;
  about: string;
  tags: string[];
  players: number;
  /** 0 when the server does not say. */
  max: number;
  whitelist: boolean;
}

export interface Servers {
  servers: Server[];
  /** AmericasM is installed on this PC. */
  installed: boolean;
  age: number;
  error: string | null;
}

export interface PwMods {
  mods: PwMod[];
  age: number;
  error: string | null;
}

export interface BuildUpdate {
  id: string;
  available: boolean;
  current: string;
  latest: string;
  mods: [string, string][];
}

export type ModKind = "beside" | "tree" | "shvi" | "tool";

export interface ModInfo {
  id: string;
  name: string;
  author: string;
  about: string;
  kind: ModKind;
  keys: string;
  page: string;
  latest: string | null;
  published: string | null;
  file: string | null;
  size: number;
  error: string | null;
  tool: string | null;
}

export interface ModFile {
  rel: string;
  name: string;
  on: boolean;
  size: number;
  place: "mods" | "shvi" | "beside";
  from: string | null;
}

export interface BuildMods {
  supports: boolean;
  files: ModFile[];
  installed: ModRecord[];
  shvi: boolean;
  natives: boolean;
}

export interface FpsStats {
  samples: number;
  avg: number | null;
  median: number | null;
  low1: number | null;
  low5: number | null;
  max: number | null;
  /** "log": the build's report lines (lows from its frame times); "window": its window
   *  title once a second. Empty for sessions recorded before this was kept. */
  from: string;
  /** Newer sessions only. */
  min?: number | null;
  /** Share 0..1 of readings under 30 fps. */
  under30?: number | null;
  draws?: number | null;
  p99_ms?: number | null;
  /** [seconds since 1970, fps], at most 240 points. */
  timeline?: [number, number][];
}

export interface Session {
  build: string;
  name: string;
  version: string;
  console: string;
  launch: string;
  started: number;
  ended: number;
  exit_code: number | null;
  ended_how: "closed" | "stopped" | "crashed";
  fps: FpsStats;
  errors: string[];
  /** Picture, mods and shaders at the start of the run. Empty on older sessions. */
  setup: SessionSetup;
  /** One line written on the session. */
  note: string;
}

export interface SessionSetup {
  resolution: string;
  upscaler: string;
  frame_generation: string;
  preset: string;
  /** Profile name, "no mods", or "mods on". */
  mods: string;
  shaders_cold: boolean;
}

export interface LivePlay {
  fps: number | null;
  avg: number | null;
  low1: number | null;
}

export interface LogSource {
  /** "game", or a path under the build such as `mods/ViceHook.log`. */
  id: string;
  name: string;
  kind: "game" | "mod";
}

export interface LogTail {
  path: string;
  text: string;
  fps: number | null;
  sources: LogSource[];
}

export interface Check {
  level: "ok" | "warn" | "bad";
  title: string;
  value: string;
  note: string;
}

export interface SystemInfo {
  gpu: string;
  vram_gb: number;
  driver: string;
  /** The date Windows reports for the driver, or "" when it has none. */
  driver_date: string;
  ram_gb: number;
  commit_gb: number;
  cpu: string;
  cores: number;
  threads: number;
  os: string;
  avx2: boolean;
  checks: Check[];
  verdict: string;
}

export interface Toolchain {
  cargo: string | null;
  version: string;
  msvc: boolean;
}

export interface LauncherUpdate {
  checked: boolean;
  available: boolean;
  tag: string;
  name: string;
  published: string;
  url: string;
  notes: string;
  error: string;
  /** This launcher's version. */
  current: string;
  /** The release's installer for "Update now"; empty when it has none. */
  setup_url: string;
  setup_sha: string;
}

// ---------- jobs ----------

export type JobStage = "download" | "check" | "unpack" | "build" | "copy" | "done" | "failed" | "";

export interface JobEvent {
  id: string;
  stage: JobStage;
  text: string;
  done: number;
  total: number;
  line?: string;
  finished: boolean;
  ok: boolean;
}

// ---------- PortWatch ----------

export interface Gta {
  fps?: number;
  vramGb?: number;
  ramGb?: number;
  render?: number;
}

export interface PwMode {
  score?: number;
  fps?: number;
  gta?: Gta;
  lab?: { score?: number; reached?: string; playable?: boolean };
  /** How many more reports a score part still needs. 0 means that part is measured. */
  need?: { perf?: number; render?: number; memory?: number; cards?: number };
  testers?: number;
  reports?: number;
  fpsRange?: [number, number];
  worksShare?: number;
  crashesPerHour?: number;
  byVendor?: Record<string, { reports: number; fps: number }>;
  byOs?: Record<string, { reports: number; fps: number }>;
}

export interface PwBuild extends PwMode {
  name: string;
  repo?: string | null;
  effortId?: string | null;
  status?: string;
  rt?: string;
  features?: Record<string, number>;
  modes?: { off?: PwMode; on?: PwMode };
}

export interface Effort {
  id: string;
  name: string;
  repo?: string;
  branch?: string;
  summary?: string;
  highlights?: string[];
  blockers?: string[];
  gpu?: string[];
  stats?: { missingStatus?: number; stars?: number };
  /** PortWatch's own picture for an effort without public code: `assets/img/...`. */
  avatar?: string | null;
}

export interface Nuked {
  name: string;
  repo: string;
  at: string;
  cause: string;
}

export interface Flagged {
  id: string;
  label: string;
  /** PortWatch's name for the group, such as "Networks of cloned repos". */
  pattern?: string;
  /** PortWatch's own sentence about the group. */
  reason?: string;
  members?: string[];
}

export interface PortWatch {
  community: {
    updated?: string;
    totals?: { testers: number; reports: number };
    builds?: Record<string, PwBuild>;
  } | null;
  tracker: { efforts?: Effort[]; nukedBuilds?: Nuked[]; flagged?: Flagged[] } | null;
  age: number;
  error: string | null;
}

// ---------- GitHub ----------

export interface Asset {
  name: string;
  size: number;
  url: string;
  digest: string | null;
  downloads?: number;
}

export interface Release {
  tag: string;
  name: string | null;
  published: string | null;
  prerelease: boolean | null;
  url: string | null;
  body: string;
  assets: Asset[];
}

export interface GitHubInfo {
  data: {
    status: number;
    message?: string;
    repo?: {
      branch: string;
      pushed: string;
      stars: number;
      archived: boolean;
      license: string | null;
      description: string | null;
      url: string;
    };
    releases?: Release[];
  } | null;
  age: number;
  error: string | null;
}

/** A row on the Builds page: PortWatch's entry, or one the launcher lists itself. */
export interface Entry {
  key: string;
  name: string;
  repo: string | null;
  pw: PwBuild | null;
  effort: Effort | null;
}

export interface ModSetting {
  rel: string;
  text: string;
}

export interface Readme {
  name: string;
  text: string;
  markdown: boolean;
}

export interface SaveSlot {
  /** "Player", "SARC0003", "SettingsProfileSettings". */
  name: string;
  /** What the game shows for it, e.g. "Gone Fishing". */
  title: string;
  /** When the game last wrote it (seconds since 1970). 0 for a built-in save. */
  at: number;
  /** Story completion the save header stores, 0–100, when the header has it. */
  pct?: number | null;
}

export interface SaveInfo {
  /** A built-in save's id, "kept:<folder>", or "backup:<folder>". */
  id: string;
  name: string;
  about: string;
  /** "full" replaces every slot; "slots" adds or replaces only its own. */
  kind: "full" | "slots";
  slots: SaveSlot[];
  size: number;
  at: number;
  /** A kept save's picture, as a data: URL. */
  picture?: string | null;
}

export interface Award {
  id: string;
  name: string;
  about: string;
  points: number;
  secret: boolean;
  unlocked: boolean;
}

/** Award flags read from the latest story save. Absent when that save could not be read. */
export interface Awards {
  score: number;
  score_total: number;
  unlocked: number;
  total: number;
  percent?: number | null;
  items: Award[];
}

export interface SavesView {
  builtin: SaveInfo[];
  /** Saves the player kept from a build. */
  kept: SaveInfo[];
  backups: SaveInfo[];
  target: string;
  custom: string;
  current: SaveSlot[];
  awards?: Awards | null;
}

export interface ModProfile {
  name: string;
  /** `place:name` of each file that is on, lowercase. */
  on: string[];
}

export interface ModProfiles {
  /** The profile last put in place, while the files still match it. */
  active: string | null;
  profiles: ModProfile[];
}

export interface Binding {
  key: string;
  group: string;
  label: string;
  about: string;
  /** What the file binds, or larp's built-in key when it binds nothing (`set` false). */
  value: string;
  set: boolean;
  classic: string;
}

export interface ControlOption {
  key: string;
  label: string;
  about: string;
  /** bool / number (larp) / float / choice (bindings.ini). */
  kind: "bool" | "number" | "float" | "choice" | "text";
  value: string;
  default: string;
  min: number;
  max: number;
}

export interface ControlsFile {
  supported: boolean;
  path: string;
  profile: "classic" | "modern" | "custom";
  bindings: Binding[];
  options: ControlOption[];
  keys: string[];
}

export interface CrashEntry {
  time: number;
  source: "larp" | "game";
  title: string;
  text: string;
}

export interface SaveSource {
  path: string;
  label: string;
  slots: SaveSlot[];
  at: number;
}

export interface ShaderStatus {
  kind: "preload" | "prepare" | "larp" | "none";
  exe: string;
  prepared: boolean;
  prepared_at: number;
  pipelines: number;
  bytes: number;
}

export interface ReleaseNote {
  key: string;
  kind: "launcher" | "build";
  build: string;
  title: string;
  repo: string;
  tag: string;
  name: string;
  published: string;
  body: string;
  url: string;
  installed: boolean;
}

/** One part of a build's or the launcher's folder (`disk.rs`). */
export interface DiskPart {
  key: string;
  label: string;
  about: string;
  bytes: number;
  files: number;
  /** The clean button's label; empty when this part is not cleaned here. */
  clean: string;
}

export interface BuildUsage {
  id: string;
  name: string;
  bytes: number;
  parts: DiskPart[];
}

export interface DiskReport {
  bytes: number;
  free: number | null;
  capacity: number | null;
  builds: BuildUsage[];
  launcher: DiskPart[];
  cleanable: number;
}

export interface RuntimeFile {
  name: string;
  ok: boolean;
}

export interface RuntimePart {
  id: string;
  label: string;
  folder: string;
  files: RuntimeFile[];
}

export interface RuntimeList {
  present: boolean;
  verified: number;
  total: number;
  parts: RuntimePart[];
}

export interface SetupRow {
  id: string;
  level: "ok" | "warn" | "bad" | "info";
  title: string;
  detail: string;
  action: string;
  action_label: string;
}

export interface SetupReport {
  rows: SetupRow[];
  todo: number;
}
