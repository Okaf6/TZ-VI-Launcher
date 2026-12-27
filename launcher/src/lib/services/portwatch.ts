// Reading PortWatch's data: the list of builds, their numbers for a ray-tracing mode, and
// whether one can be offered at all.
import type { Asset, Effort, Entry, Gta, PortWatch, PwBuild, PwMode } from "$lib/types";

export type RtMode = "best" | "off" | "on";

export const RT_OPTIONS: { value: RtMode; label: string }[] = [
  { value: "best", label: "Best" },
  { value: "off", label: "RT off" },
  { value: "on", label: "RT on" },
];

const lower = (s: string | null | undefined) => (s ?? "").toLowerCase();

/** The repository as PortWatch writes it. GitHub and LarpCity's old forge prefix come off; any other host stays. */
export function repoName(repo: string | null | undefined): string {
  let s = (repo ?? "").trim().replace(/\/+$/, "").replace(/\.git$/i, "");
  s = s.replace(/^https?:\/\//i, "").replace(/^www\./i, "");
  return s.replace(/^(?:git\.larpcity\.xyz|github\.com)\//i, "");
}

export function modeOf(b: PwBuild | null, rt: RtMode): PwMode | null {
  if (!b) return null;
  if (rt === "best") {
    // PortWatch's headline is the build's own `rt` mode (the one its main score is).
    const headline = b.rt === "on" || b.rt === "off" ? b.modes?.[b.rt] : null;
    if (headline && scoreOf(headline) != null) return headline;
    const off = b.modes?.off ?? b;
    const on = b.modes?.on ?? null;
    if (!on) return off;
    return (scoreOf(on) ?? -1) > (scoreOf(off) ?? -1) ? on : off;
  }
  return b.modes?.[rt] ?? (rt === "off" ? b : null);
}

export function scoreOf(m: PwMode | null): number | null {
  return m?.lab?.score ?? m?.score ?? null;
}

/** Testers PortWatch counts for one ray-tracing mode. The headline mode is the build's own `rt`. */
function modeTesters(b: PwBuild, mode: "on" | "off"): number {
  const m = b.modes?.[mode];
  return (b.rt === mode ? (m?.testers ?? b.testers) : m?.testers) || 0;
}

/** That mode in full. The headline mode's numbers also sit on the build itself. */
function modeBody(b: PwBuild, mode: "on" | "off"): PwMode | null {
  const m = b.modes?.[mode];
  if (m?.lab) return m;
  if (b.rt === mode && b.lab) return b;
  return m ?? null;
}

/**
 * A mode still missing a measured part of a Playable score. PortWatch keeps a half-measured
 * score off the race (`modeCounts` in its lab engine). A mode that is not Playable yet is
 * scored on the ladder alone, and that score is already complete.
 */
function modeIncomplete(b: PwBuild, mode: "on" | "off"): boolean {
  const m = modeBody(b, mode);
  if (!m?.lab?.playable) return false;
  const has = (v: number | undefined) => v != null && Number.isFinite(v);
  const parts: ["perf" | "render" | "memory", (keyof Gta)[]][] = [
    ["perf", ["fps"]],
    ["render", ["render"]],
    ["memory", ["vramGb", "ramGb"]],
  ];
  return parts.some(([part, fields]) => !(fields.some((f) => has(m.gta?.[f])) || m.need?.[part] === 0));
}

/**
 * On PortWatch's public race: still being tested, and one ray-tracing mode has 25 testers
 * with every part of its score measured. Retired and held builds stay in the file (an
 * install of one still matches) and are not ranked.
 */
export function onTheRace(b: PwBuild | null): boolean {
  if (!b || b.status !== "testing") return false;
  const counts = (mode: "on" | "off") => modeTesters(b, mode) >= 25 && !modeIncomplete(b, mode);
  return counts("on") || counts("off");
}

/**
 * On the Builds list before the public race. PortWatch lists Kelvaroq as testing, with
 * fewer than 25 reports, so it is not ranked. The sheet still offers its own releases.
 */
export function offeredEarly(repo: string | null): boolean {
  return (repo ?? "").toLowerCase() === "fablinoo/kelvaroq";
}

export function fpsOf(m: PwMode | null): number | null {
  return m?.gta?.fps ?? m?.fps ?? null;
}

export function safeId(key: string): string {
  return key.replace(/[^A-Za-z0-9._-]/g, "-").replace(/^\.+/, "").slice(0, 64) || "build";
}

function effortFor(pw: PortWatch, b: PwBuild): Effort | null {
  const efforts = pw.tracker?.efforts ?? [];
  return efforts.find((e) => (b.effortId && e.id === b.effortId) || (b.repo && lower(repoName(e.repo)) === lower(repoName(b.repo)))) ?? null;
}

/** Every build on PortWatch's list, best score first. */
export function entries(pw: PortWatch | null, rt: RtMode): Entry[] {
  const list: Entry[] = [];
  for (const [key, b] of Object.entries(pw?.community?.builds ?? {})) {
    const repo = repoName(b.repo);
    list.push({ key: safeId(key), name: b.name || key, repo: repo || null, pw: b, effort: pw ? effortFor(pw, b) : null });
  }
  // LarpCity Neo is published on the same forge as LarpCity. PortWatch does not
  // list it yet, so it has no score; the Builds sheet still offers its releases.
  if (pw?.community && !list.some((e) => e.repo?.toLowerCase() === "larpcity/larpcity-neo")) {
    list.push({ key: "larpcity-neo", name: "LarpCity Neo", repo: "larpcity/larpcity-neo", pw: null, effort: null });
  }
  list.sort((a, b) => (scoreOf(modeOf(b.pw, rt)) ?? -1) - (scoreOf(modeOf(a.pw, rt)) ?? -1));
  return list;
}

/** The page for this repository, on the host PortWatch named. */
export function repoPage(repo: string): string {
  const name = repoName(repo);
  if (name.startsWith("rad:")) {
    const [rid, node] = name.slice(4).split("@");
    return `https://radicle.network/nodes/${node || "iris.radicle.network"}/rad:${rid}`;
  }
  const parts = name.split("/");
  if (parts.length === 3 && (parts[0] ?? "").includes(".")) return `https://${name}`;
  return `https://github.com/${name}`;
}

/** The short name of the site that publishes this repository. */
export function repoHost(repo: string | null): string {
  const name = repoName(repo);
  if (name.startsWith("rad:")) return "Radicle";
  const host = name.split("/")[0] ?? "";
  if (name.split("/").length === 3 && host.includes(".")) {
    if (host === "gitlab.com") return "GitLab";
    if (host === "codefloe.com") return "Codefloe";
    if (host === "codeberg.org") return "Codeberg";
    if (host === "git.gtahub.st") return "GTA Hub";
    return host;
  }
  return "GitHub";
}

/** True when PortWatch's race names this repository as the build itself. */
function raceRepo(pw: PortWatch | null, repo: string): boolean {
  const r = lower(repoName(repo));
  return Object.values(pw?.community?.builds ?? {}).some((b) => lower(repoName(b.repo)) === r);
}

/** The flagged group this repository is in, if PortWatch lists it. */
export function flagOf(pw: PortWatch | null, repo: string | null) {
  if (!repo) return null;
  const r = lower(repoName(repo));
  const hits = (pw?.tracker?.flagged ?? []).filter((f) => (f.members ?? []).some((m) => lower(repoName(m)) === r));
  // The copies group is re-uploads. The repository the race itself links is the
  // original, even when the scout also put that name in the copies list.
  const kept = hits.filter((f) => f.id !== "copies" || !raceRepo(pw, repo));
  return kept[0] ?? null;
}

export interface Block {
  label: string;
  /** PortWatch's own sentence, when there is one. */
  title?: string;
  tone: "neutral" | "warn" | "bad";
}

/** Why a build cannot be offered, or null. "Malware" is used only when PortWatch's own note says so. */
export function blockOf(pw: PortWatch | null, e: Entry): Block | null {
  if (!e.repo) return { label: "No public source", title: "PortWatch lists this build, and it has no public repository.", tone: "neutral" };
  const flag = flagOf(pw, e.repo);
  if (flag) {
    const title = [flag.pattern, flag.reason].filter(Boolean).join(". ");
    const malware = /malware/i.test(`${flag.pattern ?? ""} ${flag.reason ?? ""}`);
    return malware
      ? { label: "Flagged as malware", title: title || "PortWatch calls this malware.", tone: "bad" }
      : { label: "Flagged", title: title || "PortWatch flags this repository.", tone: "warn" };
  }
  const n = (pw?.tracker?.nukedBuilds ?? []).find((x) => lower(repoName(x.repo)) === lower(repoName(e.repo)));
  if (n) return { label: `Taken down (${n.cause.toUpperCase()}, ${n.at})`, tone: "bad" };
  // The effort can still name an older repository. A 451 or 404 there is that old
  // repository, not the one the build lists now (Kelvaroq moved after a takedown).
  const effortRepo = lower(repoName(e.effort?.repo));
  const sameRepo = !effortRepo || effortRepo === lower(repoName(e.repo));
  const missing = sameRepo ? e.effort?.stats?.missingStatus : undefined;
  if (missing === 451) return { label: "Taken down (DMCA)", tone: "bad" };
  if (missing === 404) return { label: "Gone", tone: "bad" };
  return null;
}

/** Reports for a card or a system, matching PortWatch's name without caring about case. */
export function reported(map: Record<string, { reports?: number }> | undefined, name: string): boolean {
  if (!map) return false;
  const want = name.toLowerCase();
  return Object.entries(map).some(([k, v]) => k.toLowerCase() === want && (v.reports ?? 0) > 0);
}

export function windowsAsset(a: Asset): boolean {
  const n = a.name.toLowerCase();
  if (!/\.(zip|7z|exe)$/.test(n)) return false;
  return !/(linux|proton|macos|darwin|steamdeck|\.appimage)/.test(n);
}

/** The file most people want: Windows, the full package, for this PC's card when there is a choice. */
export function bestAsset(assets: Asset[], vendor: string): Asset | null {
  const win = assets.filter(windowsAsset);
  if (win.length === 0) return null;
  const v = vendor.toLowerCase();
  // A file's vendor counts only where the release tells its files apart by it: a build can
  // carry a vendor in its own name (larp-amd, on every file), and that says nothing. LarpCity
  // names only its AMD and Arc files ("larp-v1.3.0-amd-windows-amd-FULL.zip" beside
  // "larp-v1.3.0-windows-FULL.zip"), so a file with no vendor is the NVIDIA one there.
  const VENDORS = ["nvidia", "amd", "arc", "intel"];
  const names = win.map((a) => a.name.toLowerCase());
  const tagOf = (n: string) => VENDORS.find((t) => new RegExp(`(^|[^a-z])${t}([^a-z]|$)`).test(n) && !names.every((m) => m.includes(t))) ?? null;
  const tagged = names.some((n) => tagOf(n) !== null);
  const scored = win.map((a) => {
    const n = a.name.toLowerCase();
    let s = 0;
    if (n.includes("full")) s += 4;
    if (n.includes("update")) s -= 3;
    if (n.endsWith(".zip")) s += 2;
    if (n.endsWith(".exe") && !/(setup|install)/.test(n)) s -= 1;
    if (n.includes("windows") || n.includes("win64")) s += 1;
    if (tagged && v) {
      const tag = tagOf(n);
      const mine = tag === v || (v === "intel" && tag === "arc");
      if (mine) s += 3;
      else if (tag) s -= 4;
    }
    return { a, s };
  });
  scored.sort((x, y) => y.s - x.s);
  return scored[0]?.a ?? null;
}

export const FEATURE_NAMES: Record<string, string> = {
  lighting: "Lighting",
  shadows: "Shadows",
  textures: "Textures",
  characters: "Characters",
  vegetation: "Vegetation",
  water: "Water",
  sky: "Sky",
  reflections: "Reflections",
  raytracing: "Ray tracing",
  vehicles: "Vehicles",
  hud: "HUD",
};
