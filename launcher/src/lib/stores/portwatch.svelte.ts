import { api, errorText } from "$lib/api/commands";
import { entries, repoName, type RtMode } from "$lib/services/portwatch";
import type { Entry, PortWatch } from "$lib/types";

class PortWatchStore {
  data = $state<PortWatch | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  rt = $state<RtMode>("best");
  list = $derived<Entry[]>(entries(this.data, this.rt));

  async load(force = false) {
    this.loading = true;
    try {
      this.data = await api.portwatch(force);
      this.error = this.data.error;
    } catch (e) {
      this.error = errorText(e);
    } finally {
      this.loading = false;
    }
  }

  byKey(key: string): Entry | null {
    return this.list.find((e) => e.key === key) ?? null;
  }

  /** The entry for an installed build: by id, else by repository. */
  forInstall(id: string, repo: string): Entry | null {
    const want = repoName(repo).toLowerCase();
    return this.byKey(id) ?? (want ? this.list.find((e) => repoName(e.repo).toLowerCase() === want) ?? null : null);
  }
}

export const portwatch = new PortWatchStore();
