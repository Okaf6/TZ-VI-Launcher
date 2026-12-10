// What a session was running, and how it compares with the runs around it.
// Older sessions have an empty setup: nothing is invented for them.

import type { Session, SessionSetup } from "$lib/types";

const PRESET: Record<string, string> = {
  "ultra-low": "Ultra low",
  low: "Low",
  medium: "Medium",
  high: "High",
  "very-high": "Very high",
  "ultra-high": "Ultra high",
  max: "Max",
  lab: "PortWatch Lab",
};

function hasSetup(u: SessionSetup | undefined): boolean {
  if (!u) return false;
  return !!(u.resolution || u.upscaler || u.frame_generation || u.preset || u.mods || u.shaders_cold);
}

/** The same picture, mods and build: runs that can be averaged together. */
export function fingerprint(s: Session): string {
  const u = s.setup;
  if (!hasSetup(u)) return "";
  return [s.version, u.resolution, u.upscaler, u.frame_generation, u.preset, u.mods, u.shaders_cold ? "cold" : ""].join("\u0001");
}

/** One line under the session time. Empty when the run was recorded before this was kept. */
export function setupLine(s: Session): string {
  const u = s.setup;
  if (!hasSetup(u)) return "";
  const parts: string[] = [];
  const preset = u.preset ? PRESET[u.preset] : undefined;
  if (preset) parts.push(preset);
  if (u.resolution && u.resolution !== "default") parts.push(u.resolution);
  if (u.upscaler && u.upscaler !== "default") parts.push(upscaler(u.upscaler));
  if (u.frame_generation && u.frame_generation !== "default") {
    parts.push(u.frame_generation === "off" ? "no frame generation" : `frame generation ${u.frame_generation}`);
  }
  if (u.mods) parts.push(u.mods === "no mods" ? "no mods" : u.mods);
  if (u.shaders_cold) parts.push("shaders not ready");
  return parts.join(" · ");
}

function upscaler(v: string): string {
  return v.replace(/\bdlss\b/i, "DLSS").replace(/\bfsr\b/i, "FSR").replace(/\bxess\b/i, "XeSS");
}

export interface ChangeDelta {
  /** The thing that changed, in the player's words. */
  what: string;
  avg: number;
  low1: number | null;
  /** How many earlier runs were averaged. One lucky run is not the whole comparison. */
  runs: number;
}

/**
 * When this run's setup differs from the one before it, the change against the average of
 * up to three earlier runs that shared that setup. Null when the setup matches the run
 * before, or when either side has no frame rate.
 */
export function changeDelta(newestFirst: Session[], s: Session): ChangeDelta | null {
  const mine = fingerprint(s);
  if (!mine || s.fps.avg == null) return null;
  const i = newestFirst.findIndex((x) => x.build === s.build && x.started === s.started);
  if (i < 0) return null;
  const older = newestFirst.slice(i + 1).filter((x) => x.build === s.build);
  const prev = older[0];
  if (!prev) return null;
  const before = fingerprint(prev);
  if (!before || before === mine) return null;
  const group = [prev];
  for (const x of older.slice(1)) {
    if (fingerprint(x) !== before || group.length >= 3) break;
    group.push(x);
  }
  const rated = group.filter((x) => x.fps.avg != null);
  if (!rated.length) return null;
  const avg = rated.reduce((a, x) => a + (x.fps.avg ?? 0), 0) / rated.length;
  const lows = rated.filter((x) => x.fps.low1 != null);
  const low1 = lows.length ? lows.reduce((a, x) => a + (x.fps.low1 ?? 0), 0) / lows.length : null;
  return { what: changed(prev.setup, s.setup, prev.version, s.version), avg: s.fps.avg - avg, low1: s.fps.low1 != null && low1 != null ? s.fps.low1 - low1 : null, runs: rated.length };
}

function changed(before: SessionSetup, now: SessionSetup, v0: string, v1: string): string {
  if (before.upscaler !== now.upscaler && now.upscaler) return upscaler(now.upscaler);
  if (before.mods !== now.mods && now.mods) return now.mods === "no mods" ? "no mods" : now.mods;
  const preset = now.preset ? PRESET[now.preset] : undefined;
  if (before.preset !== now.preset && preset) return preset;
  if (v0 !== v1 && v1) return v1;
  if (before.resolution !== now.resolution && now.resolution) return now.resolution;
  if (before.frame_generation !== now.frame_generation) return now.frame_generation === "off" ? "no frame generation" : `frame generation ${now.frame_generation || "changed"}`;
  if (before.shaders_cold !== now.shaders_cold) return now.shaders_cold ? "shaders not ready" : "shaders ready";
  return "this setup";
}

export interface ModCost {
  withAvg: number;
  bareAvg: number;
  withN: number;
  bareN: number;
}

/** Last few runs of a profile against the last few with mods off. Null until both exist. */
export function modCost(newestFirst: Session[], mods: string): ModCost | null {
  if (!mods || mods === "no mods") return null;
  const mine = newestFirst.filter((s) => s.setup?.mods === mods && s.fps.avg != null).slice(0, 5);
  const bare = newestFirst.filter((s) => s.setup?.mods === "no mods" && s.fps.avg != null).slice(0, 5);
  if (!mine.length || !bare.length) return null;
  const avg = (xs: Session[]) => xs.reduce((a, s) => a + (s.fps.avg ?? 0), 0) / xs.length;
  return { withAvg: avg(mine), bareAvg: avg(bare), withN: mine.length, bareN: bare.length };
}
