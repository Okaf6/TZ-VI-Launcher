// Reading PortWatch's data: the list of builds, their numbers for a ray-tracing mode, and
// whether one can be offered at all.
import type { Asset, Effort, Entry, PortWatch, PwBuild, PwMode } from "$lib/types";

export type RtMode = "off" | "on";

/** Builds the launcher always lists, with or without PortWatch numbers. */
export const FEATURED: Entry[] = [
  {
    key: "larpcity",
    name: "LarpCity",
    repo: "larpcity/larp",
    pw: null,
    effort: null,
    featured: "larp's own continuation, with full Windows releases (NVIDIA, AMD test) and start scripts.",
  },
];

const lower = (s: string | null | undefined) => (s ?? "").toLowerCase();

export function modeOf(b: PwBuild | null, rt: RtMode): PwMode | null {
  if (!b) return null;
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

/** Every build: the featured ones first, then PortWatch's, best score first. */
export function entries(pw: PortWatch | null, rt: RtMode): Entry[] {
  const list: Entry[] = [];
  for (const [key, b] of Object.entries(pw?.community?.builds ?? {})) {
    list.push({ key: safeId(key), name: b.name || key, repo: b.repo ?? null, pw: b, effort: pw ? effortFor(pw, b) : null });
  }
  list.sort((a, b) => (scoreOf(modeOf(b.pw, rt)) ?? -1) - (scoreOf(modeOf(a.pw, rt)) ?? -1));
  const featured = FEATURED.filter((f) => !list.some((e) => lower(e.repo) === lower(f.repo)));
  return [...featured, ...list];
}

export function flagged(pw: PortWatch | null, repo: string | null): boolean {
  if (!repo) return false;
  const r = lower(repo);
  return (pw?.tracker?.flagged ?? []).some((f) => (f.members ?? []).some((m) => m.toLowerCase() === r));
}

/** Why a build cannot be offered, or null. */
export function blocked(pw: PortWatch | null, e: Entry): string | null {
  if (!e.repo) return "No public source";
  if (flagged(pw, e.repo)) return "Flagged as malware";
  const n = (pw?.tracker?.nukedBuilds ?? []).find((x) => lower(x.repo) === lower(e.repo));
  if (n) return `Taken down (${n.cause.toUpperCase()}, ${n.at})`;
  const missing = e.effort?.stats?.missingStatus;
  if (missing === 451) return "Taken down (DMCA)";
  if (missing === 404) return "Gone from GitHub";
  return null;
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
