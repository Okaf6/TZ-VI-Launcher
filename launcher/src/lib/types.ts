// The shapes the Rust commands return. Kept in step with src-tauri/src/*.rs.

export type ConsoleKind = "series-s" | "series-x";
export type Controls = "mnk" | "xbox" | "ps";
export type Accent = "violet" | "pink" | "cyan" | "lime" | "amber";
export type LaunchMode = "script" | "exe";

export interface Config {
  game_dir: string;
  console: ConsoleKind;
  controls: Controls;
  selected: string;
  minimize: boolean;
  accent: Accent;
  /** The shared save folder, or "" for each build's own. */
  save_dir: string;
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
  kind: "release" | "source";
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
}

export interface BuildOption {
  key: string;
  value: string;
  default: string;
  about: string;
  choices: string[];
  hint: string;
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
  place: "mods" | "shvi";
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
}

export interface LogTail {
  path: string;
  text: string;
  fps: number | null;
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
  lab?: { score?: number; reached?: string };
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
}

export interface SaveInfo {
  /** A built-in save's id, or "backup:<folder>". */
  id: string;
  name: string;
  about: string;
  /** "full" replaces every slot; "slots" adds or replaces only its own. */
  kind: "full" | "slots";
  slots: SaveSlot[];
  size: number;
  at: number;
}

export interface SavesView {
  builtin: SaveInfo[];
  backups: SaveInfo[];
  target: string;
  custom: string;
  current: SaveSlot[];
}
