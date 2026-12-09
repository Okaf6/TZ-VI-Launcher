import type { Install } from "$lib/types";

/**
 * NVIDIA's shader heap for a larp build. LarpCity's own split: 1 GB on an 8–10 GB card,
 * 2 GB from 12 GB up. 2 GB on an 8 GB card fills it, and the shadow copies then crash.
 */
export function shaderHeapMb(vramGb: number | null | undefined): 1024 | 2048 {
  return (vramGb ?? 0) >= 11.5 ? 2048 : 1024;
}

/** larp-family builds: their program is larp*.exe. They take mods and the NVIDIA fix. */
export function isLarp(i: Install): boolean {
  const name = i.exe.split("\\").pop()?.toLowerCase() ?? "";
  return name.startsWith("larp");
}
