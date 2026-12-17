import type { Install } from "$lib/types";

/**
 * NVIDIA's shader heap for a larp build. LarpCity's own split: 1 GB on an 8–10 GB card,
 * 2 GB from 12 GB up. 2 GB on an 8 GB card fills it, and the shadow copies then crash.
 */
export function shaderHeapMb(vramGb: number | null | undefined): 1024 | 2048 {
  return (vramGb ?? 0) >= 11.5 ? 2048 : 1024;
}

/** larp-family builds: their program is larp*.exe. They take mods and the NVIDIA `nv-profile` fix. */
/** revive.exe. It keeps the game path in its own settings file. */
export function isRevive(i: Install): boolean {
  const name = i.exe.split(/[/\\]/).pop()?.toLowerCase() ?? "";
  const stem = name.endsWith(".exe") ? name.slice(0, -4) : name;
  return stem === "revive" || stem === "victoryx";
}

/** vodka.exe and larp*.exe. The simulation patch is only for those. */
export function vodkaOrLarp(i: Install): boolean {
  const name = i.exe.split(/[/\\]/).pop()?.toLowerCase() ?? "";
  const stem = name.endsWith(".exe") ? name.slice(0, -4) : name;
  return stem === "vodka" || stem.startsWith("larp");
}

/** Kelvaroq. Play starts its engine; picture settings are its graphics.json. */
export function isKelvaroq(i: Install): boolean {
  if ((i.repo ?? "").toLowerCase() === "fablinoo/kelvaroq") return true;
  const name = i.exe.split(/[/\\]/).pop()?.toLowerCase() ?? "";
  return name.startsWith("kelvaroq-engine") || name.startsWith("kelvaroq-cli");
}

export function isLarp(i: Install): boolean {
  const name = i.exe.split("\\").pop()?.toLowerCase() ?? "";
  return name.startsWith("larp");
}

/**
 * Every installed PortWatch build can open Controls. The tab reads `controls.ini` or
 * `bindings.ini` when present; otherwise it says the file is missing. Do not gate on
 * exe names — forks rename the program.
 */
export function hasControls(_i: Install): boolean {
  return true;
}
