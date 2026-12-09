import { api } from "$lib/api/commands";
import type { SystemInfo, Toolchain } from "$lib/types";

class SystemStore {
  info = $state<SystemInfo | null>(null);
  tools = $state<Toolchain | null>(null);
  loading = $state(false);

  /** "nvidia", "amd", "intel" or "". */
  vendor = $derived.by(() => {
    const g = (this.info?.gpu ?? "").toLowerCase();
    if (g.includes("nvidia")) return "nvidia";
    if (g.includes("amd") || g.includes("radeon")) return "amd";
    if (g.includes("intel")) return "intel";
    return "";
  });

  worst = $derived.by(() => {
    const c = this.info?.checks ?? [];
    if (c.some((x) => x.level === "bad")) return "bad";
    if (c.some((x) => x.level === "warn")) return "warn";
    return c.length ? "ok" : "";
  });

  async load() {
    this.loading = true;
    try {
      const [info, tools] = await Promise.all([api.systemInfo(), api.toolchain()]);
      this.info = info;
      this.tools = tools;
    } finally {
      this.loading = false;
    }
  }
}

export const system = new SystemStore();
