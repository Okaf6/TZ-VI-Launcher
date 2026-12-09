// Reading PortWatch's data: the list of builds, their numbers for a ray-tracing mode, and
// whether one can be offered at all.
import type { Asset, Effort, Entry, PortWatch, PwBuild, PwMode } from "$lib/types";

export type RtMode = "best" | "off" | "on";

export const RT_OPTIONS: { value: RtMode; label: string }[] = [
  { value: "best", label: "Best" },
  { value: "off", label: "RT off" },
  { value: "on", label: "RT on" },
];

const lower = (s: string | null | undefined) => (s ?? "").toLowerCase();

export function modeOf(b: PwBuild | null, rt: RtMode): PwMode | null {
  if (!b) return null;
  if (rt === "best") {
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

export function fpsOf(m: PwMode | null): number | null {
  return m?.gta?.fps ?? m?.fps ?? null;
}

export function safeId(key: string): string {
  return key.replace(/[^A-Za-z0-9._-]/g, "-").replace(/^\.+/, "").slice(0, 64) || "build";
}

function effortFor(pw: PortWatch, b: PwBuild): Effort | null {
  const efforts = pw.tracker?.efforts ?? [];
  return efforts.find((e) => (b.effortId && e.id === b.effortId) || (b.repo && lower(e.repo) === lower(b.repo))) ?? null;
}

/** Every build on PortWatch's list, best score first. */
export function entries(pw: PortWatch | null, rt: RtMode): Entry[] {
  const list: Entry[] = [];
  for (const [key, b] of Object.entries(pw?.community?.builds ?? {})) {
    list.push({ key: safeId(key), name: b.name || key, repo: b.repo ?? null, pw: b, effort: pw ? effortFor(pw, b) : null });
  }
  list.sort((a, b) => (scoreOf(modeOf(b.pw, rt)) ?? -1) - (scoreOf(modeOf(a.pw, rt)) ?? -1));
  return list;
}

/** The flagged group this repository is in, if PortWatch lists it. */
export function flagOf(pw: PortWatch | null, repo: string | null) {
  if (!repo) return null;
  const r = lower(repo);
  return (pw?.tracker?.flagged ?? []).find((f) => (f.members ?? []).some((m) => m.toLowerCase() === r)) ?? null;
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
  const n = (pw?.tracker?.nukedBuilds ?? []).find((x) => lower(x.repo) === lower(e.repo));
  if (n) return { label: `Taken down (${n.cause.toUpperCase()}, ${n.at})`, tone: "bad" };
  const missing = e.effort?.stats?.missingStatus;
  if (missing === 451) return { label: "Taken down (DMCA)", tone: "bad" };
  if (missing === 404) return { label: "Gone from GitHub", tone: "bad" };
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

/** The card a release's tag is for ("amd", "arc", "linux"), "" for the NVIDIA or only line. LarpCity's
 *  1.3.1 pre-releases give each card its own release (v1.3.1-amd-rc.3 beside v1.3.1-rc.3). */
export function tagCard(tag: string): string {
  const parts = tag.toLowerCase().split(/[^a-z0-9]+/);
  if (parts.includes("amd")) return "amd";
  if (parts.includes("arc") || parts.includes("intel")) return "arc";
  if (parts.includes("linux") || parts.includes("proton")) return "linux";
  return "";
}

/** Releases for this PC's card, where the repository splits its releases by card in the tag. */
export function releasesForCard<R extends { tag: string }>(releases: R[], vendor: string): R[] {
  const rest = releases.filter((r) => tagCard(r.tag) !== "linux");
  const mine = vendor === "amd" ? "amd" : vendor === "intel" ? "arc" : vendor === "nvidia" ? "" : null;
  if (mine === null || !rest.some((r) => tagCard(r.tag) !== "")) return rest;
  return rest.filter((r) => tagCard(r.tag) === mine);
}

/** A package that only updates an install (LarpCity's -UPDATE.zip). */
export function updateOnly(a: Asset): boolean {
  return /(^|[^a-z])update([^a-z]|$)/.test(a.name.toLowerCase());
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
